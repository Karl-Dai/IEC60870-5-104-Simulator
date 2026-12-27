use crate::state::{AppState, ConnectionInfo, IncrementalDataResponse, MasterConnectionState, ReceivedDataPointInfo};
use iec104sim_core::config::{MasterConfigFile, MasterSnapshotPoint};
use iec104sim_core::log_collector::LogCollector;
use iec104sim_core::log_entry::LogEntry;
use iec104sim_core::master::{
    ControlResult, MasterConfig, MasterConnection, Socks5Config, TlsConfig,
    TlsVersionPolicy,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_store::StoreExt;

const WORKSPACE_STORE_FILE: &str = "master_workspace.json";
const WORKSPACE_STORE_KEY: &str = "workspace";

// ---------------------------------------------------------------------------
// Event Payloads
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ConnectionStateEvent {
    pub id: String,
    pub state: String,
}

// ---------------------------------------------------------------------------
// Connection Commands
// ---------------------------------------------------------------------------

// Intentionally no `Debug`: this request can contain a SOCKS5 password.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateConnectionRequest {
    pub target_address: String,
    pub port: u16,
    /// All Common Addresses to talk to over this connection. If absent or
    /// empty, falls back to `[common_address]` (legacy single-CA field) or
    /// finally `[1]`.
    #[serde(default)]
    pub common_addresses: Option<Vec<u16>>,
    /// Legacy single-CA field. Kept for backward compatibility with older
    /// frontend builds; ignored when `common_addresses` is non-empty.
    pub common_address: Option<u16>,
    pub timeout_ms: Option<u64>,
    /// Optional SOCKS5 proxy. Authentication is enabled when both username
    /// and password are non-empty.
    pub use_socks5: Option<bool>,
    pub socks5_proxy_address: Option<String>,
    pub socks5_proxy_port: Option<u16>,
    pub socks5_username: Option<String>,
    pub socks5_password: Option<String>,
    pub socks5_remote_dns: Option<bool>,
    /// TLS configuration
    pub use_tls: Option<bool>,
    pub ca_file: Option<String>,
    pub cert_file: Option<String>,
    pub key_file: Option<String>,
    pub accept_invalid_certs: Option<bool>,
    /// TLS version policy: "auto" | "tls12_only" | "tls13_only" (default: "auto")
    pub tls_version: Option<String>,
    // ---- IEC 60870-5-104 protocol parameters (all optional; defaults from
    //      MasterConfig when absent). Frontend sends these as JSON numbers. ----
    pub t0: Option<u32>,
    /// Fixed delay between automatic reconnect attempts. Independent from T0.
    pub channel_retry_s: Option<u32>,
    pub t1: Option<u32>,
    pub t2: Option<u32>,
    pub t3: Option<u32>,
    pub k: Option<u16>,
    pub w: Option<u16>,
    /// QOI for general interrogation (1..=255). 20 = global station.
    pub default_qoi: Option<u8>,
    /// QCC for counter interrogation (1..=255). 5 = total + no freeze.
    pub default_qcc: Option<u8>,
    /// Period (s) for auto general interrogation. 0 disables.
    pub interrogate_period_s: Option<u32>,
    /// Period (s) for auto counter interrogation. 0 disables.
    pub counter_interrogate_period_s: Option<u32>,
    /// 广播公共地址(默认 0xFFFF;0xFF00 是某些方言)。
    pub broadcast_address: Option<u16>,
}

impl CreateConnectionRequest {
    /// Resolve the final list of CAs from the request, applying backward-compat
    /// rules. Always returns at least one element.
    fn resolve_cas(&self) -> Vec<u16> {
        if let Some(list) = &self.common_addresses {
            if !list.is_empty() {
                return list.clone();
            }
        }
        vec![self.common_address.unwrap_or(1)]
    }
}

/// Map the core TLS version policy to the string the frontend `<select>` uses.
fn tls_version_str(p: TlsVersionPolicy) -> &'static str {
    match p {
        TlsVersionPolicy::Auto => "auto",
        TlsVersionPolicy::Tls12Only => "tls12_only",
        TlsVersionPolicy::Tls13Only => "tls13_only",
    }
}

impl ConnectionInfo {
    /// Single source of truth for building the DTO from a live connection's
    /// config — used by both `create_connection` and `list_connections` so
    /// the TLS paths/policy are echoed identically. Without this, the edit
    /// dialog had no way to read a connection's real cert paths and fell back
    /// to a shared localStorage blob, making cert-path edits appear to revert.
    fn from_config(
        id: String,
        state: String,
        common_addresses: Vec<u16>,
        cfg: &MasterConfig,
        timing_corrections: Vec<iec104sim_core::timing::TimingCorrection>,
    ) -> Self {
        ConnectionInfo {
            id,
            target_address: cfg.target_address.clone(),
            port: cfg.port,
            common_addresses,
            state,
            use_socks5: cfg.socks5.enabled,
            socks5_proxy_address: cfg.socks5.proxy_address.clone(),
            socks5_proxy_port: cfg.socks5.proxy_port,
            socks5_username: cfg.socks5.username.clone(),
            socks5_password: cfg.socks5.password.clone(),
            socks5_remote_dns: cfg.socks5.remote_dns,
            use_tls: cfg.tls.enabled,
            ca_file: cfg.tls.ca_file.clone(),
            cert_file: cfg.tls.cert_file.clone(),
            key_file: cfg.tls.key_file.clone(),
            accept_invalid_certs: cfg.tls.accept_invalid_certs,
            tls_version: tls_version_str(cfg.tls.version).to_string(),
            t0: cfg.t0,
            channel_retry_s: cfg.channel_retry_s,
            t1: cfg.t1,
            t2: cfg.t2,
            t3: cfg.t3,
            k: cfg.k,
            w: cfg.w,
            default_qoi: cfg.default_qoi,
            default_qcc: cfg.default_qcc,
            interrogate_period_s: cfg.interrogate_period_s,
            counter_interrogate_period_s: cfg.counter_interrogate_period_s,
            timing_corrections,
            broadcast_address: cfg.broadcast_address,
        }
    }
}

/// Fully validated, side-effect-free connection input. Config-file loading
/// prepares every entry before it touches the live workspace, so a bad entry
/// can never leave a partially imported table behind.
struct PreparedConnection {
    config: MasterConfig,
    common_addresses: Vec<u16>,
    snapshot: Vec<MasterSnapshotPoint>,
    timing_corrections: Vec<iec104sim_core::timing::TimingCorrection>,
}

/// A constructed connection whose app-facing background tasks have not been
/// started yet. This lets a config replacement build the complete new table,
/// swap it into AppState once, and only then expose watchers/events.
struct PendingConnection {
    id: String,
    state: MasterConnectionState,
    info: ConnectionInfo,
    state_rx: tokio::sync::watch::Receiver<iec104sim_core::master::MasterState>,
    flush_rx: tokio::sync::mpsc::UnboundedReceiver<iec104sim_core::ca_debouncer::CaFlushEvent>,
}

struct ConnectionActivation {
    id: String,
    state_rx: tokio::sync::watch::Receiver<iec104sim_core::master::MasterState>,
    flush_rx: tokio::sync::mpsc::UnboundedReceiver<iec104sim_core::ca_debouncer::CaFlushEvent>,
}

struct ReplacementOutcome {
    imported: usize,
    activations: Vec<ConnectionActivation>,
    retired: HashMap<String, MasterConnectionState>,
    corrected_events: Vec<TimingCorrectedEvent>,
}

fn prepare_connection(
    request: CreateConnectionRequest,
    snapshot: Vec<MasterSnapshotPoint>,
) -> Result<PreparedConnection, String> {
    let common_addresses = request.resolve_cas();

    let socks5_defaults = Socks5Config::default();
    let socks5 = Socks5Config {
        enabled: request.use_socks5.unwrap_or(false),
        proxy_address: request
            .socks5_proxy_address
            .unwrap_or(socks5_defaults.proxy_address)
            .trim()
            .to_string(),
        proxy_port: request
            .socks5_proxy_port
            .unwrap_or(socks5_defaults.proxy_port),
        username: request.socks5_username.unwrap_or_default(),
        password: request.socks5_password.unwrap_or_default(),
        remote_dns: request
            .socks5_remote_dns
            .unwrap_or(socks5_defaults.remote_dns),
    };
    socks5
        .validate()
        .map_err(|error| format!("SOCKS5 配置无效: {error}"))?;

    let mut config = MasterConfig {
        target_address: request.target_address,
        port: request.port,
        // Core's MasterConfig still tracks a single "primary" CA used for
        // identification/defaults inside the protocol layer. Multi-CA fan-out
        // happens at this app's command layer, so keep the first as primary.
        common_address: common_addresses[0],
        timeout_ms: request.timeout_ms.unwrap_or(3000),
        socks5,
        tls: TlsConfig {
            enabled: request.use_tls.unwrap_or(false),
            ca_file: request.ca_file.unwrap_or_default(),
            cert_file: request.cert_file.unwrap_or_default(),
            key_file: request.key_file.unwrap_or_default(),
            pkcs12_file: String::new(),
            pkcs12_password: String::new(),
            accept_invalid_certs: request.accept_invalid_certs.unwrap_or(false),
            version: match request.tls_version.as_deref() {
                Some("tls12_only") => TlsVersionPolicy::Tls12Only,
                Some("tls13_only") => TlsVersionPolicy::Tls13Only,
                _ => TlsVersionPolicy::Auto,
            },
        },
        ..MasterConfig::default()
    };
    // Override the per-protocol params from the request when supplied.
    if let Some(v) = request.t0 {
        config.t0 = v;
    }
    if let Some(v) = request.channel_retry_s {
        config.channel_retry_s = v;
    }
    if let Some(v) = request.t1 {
        config.t1 = v;
    }
    if let Some(v) = request.t2 {
        config.t2 = v;
    }
    if let Some(v) = request.t3 {
        config.t3 = v;
    }
    if let Some(v) = request.k {
        config.k = v;
    }
    if let Some(v) = request.w {
        config.w = v;
    }
    if let Some(v) = request.default_qoi {
        config.default_qoi = v;
    }
    if let Some(v) = request.default_qcc {
        config.default_qcc = v;
    }
    if let Some(v) = request.interrogate_period_s {
        config.interrogate_period_s = v;
    }
    if let Some(v) = request.counter_interrogate_period_s {
        config.counter_interrogate_period_s = v;
    }
    if let Some(bcast) = request.broadcast_address {
        config.broadcast_address = bcast;
    }

    // Authoritative timing normalization: enforce t2<t1<t3 and w≤⌊2k/3⌋ before
    // the config takes effect. Covers direct creation, load_config and import
    // (both funnel through here). Corrections are echoed back to the frontend.
    let timing_corrections = config.normalize_timing();

    Ok(PreparedConnection {
        config,
        common_addresses,
        snapshot,
        timing_corrections,
    })
}

async fn materialize_connection(id: String, prepared: PreparedConnection) -> PendingConnection {
    let PreparedConnection {
        config,
        common_addresses,
        snapshot,
        timing_corrections,
    } = prepared;

    let (ca_inbox, flush_rx, debouncer_handle) =
        // 安静期 1s:Goldwind 现场 GI 应答帧通常在 ~100ms 内全部到达,
        // 1s 足以聚批且让用户感觉"按一下即响应"。原 3s 在现场显得卡顿。
        iec104sim_core::ca_debouncer::spawn(std::time::Duration::from_millis(1000));

    let log_collector = Arc::new(LogCollector::new());
    // 默认关闭,LogPanel 展开时由前端通过 set_logging_enabled 打开。
    log_collector.set_enabled(false);
    let connection = MasterConnection::new(config.clone())
        .with_log_collector(log_collector.clone())
        .with_ca_inbox(ca_inbox);
    connection.set_configured_cas(common_addresses.clone());

    if !snapshot.is_empty() {
        let mut data = connection.received_data.write().await;
        for sp in snapshot {
            data.insert(sp.ca, sp.point);
        }
    }

    let state_rx = connection.subscribe_state();
    let info = ConnectionInfo::from_config(
        id.clone(),
        format!("{:?}", connection.state()),
        common_addresses.clone(),
        &config,
        timing_corrections,
    );

    // The worker exits when the ca_inbox owned by MasterConnection closes.
    // Dropping JoinHandle deliberately detaches it, matching the established
    // per-connection lifetime model.
    drop(debouncer_handle);

    PendingConnection {
        id,
        state: MasterConnectionState {
            connection,
            log_collector,
            reconnect_enabled: false,
            common_addresses,
        },
        info,
        state_rx,
        flush_rx,
    }
}

fn activate_connection(app_handle: AppHandle, activation: ConnectionActivation) {
    let ConnectionActivation {
        id,
        state_rx,
        mut flush_rx,
    } = activation;

    // 状态督导任务:把 core 的状态变化转发给前端,并在连接建立过之后异常
    // 掉线时按 Channel Retry 固定间隔自动重连。连接被删除(`delete_connection`)→ state_tx
    // 关闭 → 任务退出。重连决策逻辑见 `crate::reconnect`。
    let emit_handle = app_handle.clone();
    let emit_id = id.clone();
    let reconnect_handle = app_handle.clone();
    let reconnect_id = id.clone();
    tokio::spawn(crate::reconnect::run_state_supervisor(
        state_rx,
        move |new_state| {
            let _ = emit_handle.emit(
                "connection-state",
                ConnectionStateEvent {
                    id: emit_id.clone(),
                    state: format!("{:?}", new_state),
                },
            );
        },
        move || {
            let app = reconnect_handle.clone();
            let id = reconnect_id.clone();
            async move {
                let st: State<'_, AppState> = app.state();
                crate::reconnect::reconnect_after_delay(&st, &id).await;
            }
        },
    ));

    // Forward flush events from the ca_debouncer to the frontend.
    {
        let app = app_handle.clone();
        let id_clone = id.clone();
        tokio::spawn(async move {
            use tauri::Manager;
            while let Some(ev) = flush_rx.recv().await {
                let state: State<'_, AppState> = app.state();
                let (added, all_cas) = {
                    // 单次 write guard:同时扩 MasterConnection.configured_cas(供广播过滤)
                    // 与 MasterConnectionState.common_addresses(供 list_connections 暴露给前端)。
                    // 两边必须同步,否则 list_connections 不会看到新学到的 CA,前端连接树不刷出新节点。
                    let mut guard = state.connections.write().await;
                    let Some(c) = guard.get_mut(&id_clone) else {
                        break;
                    };
                    let added = c.connection.extend_configured_cas(&ev.new_cas);
                    if !added.is_empty() {
                        c.common_addresses.extend(added.iter().copied());
                    }
                    let all_cas = if added.is_empty() {
                        Vec::new()
                    } else {
                        c.connection.configured_cas()
                    };
                    (added, all_cas)
                };
                if !added.is_empty() {
                    if let Err(error) = persist_workspace(&state, &app).await {
                        log::warn!(
                            "failed to persist master workspace after discovering common addresses: {error}"
                        );
                    }
                    let payload = serde_json::json!({
                        "id": id_clone,
                        "common_addresses": all_cas,
                        "added": added,
                    });
                    let _ = app.emit("connection-cas-updated", payload);
                }
            }
        });
    }
}

async fn retire_connections(retired: HashMap<String, MasterConnectionState>) {
    let mut cleanup_tasks = Vec::with_capacity(retired.len());
    for (_, mut conn_state) in retired {
        // Disconnect + drop the per-connection caches (15k+ point HashMap, log
        // buffer, receiver task) off the Tauri command thread. disconnect() has
        // a 2s internal timeout, so each cleanup task is independently bounded.
        cleanup_tasks.push(tokio::spawn(async move {
            let _ = conn_state.connection.disconnect().await;
        }));
    }
    // Await every retirement concurrently-started above. The live AppState map
    // and workspace mutation lock were released by replace_connections_impl,
    // so slow socket teardown cannot block access to the new workspace.
    for task in cleanup_tasks {
        let _ = task.await;
    }
}

async fn replace_connections_impl(
    state: &AppState,
    prepared: Vec<PreparedConnection>,
) -> Result<ReplacementOutcome, String> {
    let _workspace_guard = state.workspace_mutation.lock().await;
    let imported = prepared.len();
    let imported_u32 =
        u32::try_from(imported).map_err(|_| format!("配置中的连接数量过多: {imported}"))?;
    let first_id = *state.next_connection_id.read().await;
    let next_id = first_id
        .checked_add(imported_u32)
        .ok_or_else(|| "连接 ID 已耗尽,无法加载配置".to_string())?;

    let mut new_connections = HashMap::with_capacity(imported);
    let mut activations = Vec::with_capacity(imported);
    let mut corrected_events = Vec::new();

    for (offset, prepared_connection) in prepared.into_iter().enumerate() {
        let number = first_id + u32::try_from(offset).expect("connection count checked above");
        let pending = materialize_connection(format!("conn_{number}"), prepared_connection).await;

        if !pending.info.timing_corrections.is_empty() {
            corrected_events.push(TimingCorrectedEvent {
                target_address: pending.info.target_address.clone(),
                corrections: pending.info.timing_corrections.clone(),
            });
        }

        let id = pending.id.clone();
        new_connections.insert(id.clone(), pending.state);
        activations.push(ConnectionActivation {
            id,
            state_rx: pending.state_rx,
            flush_rx: pending.flush_rx,
        });
    }

    // Both values are committed while the workspace mutation guard is held.
    // `connections` changes in exactly one operation, so readers can observe
    // either the complete old workspace or the complete new workspace.
    let retired = {
        let mut counter = state.next_connection_id.write().await;
        let mut connections = state.connections.write().await;
        let retired = std::mem::replace(&mut *connections, new_connections);
        *counter = next_id;
        retired
    };

    Ok(ReplacementOutcome {
        imported,
        activations,
        retired,
        corrected_events,
    })
}

#[tauri::command]
pub async fn create_connection(
    state: State<'_, AppState>,
    app_handle: AppHandle,
    request: CreateConnectionRequest,
) -> Result<ConnectionInfo, String> {
    state.wait_workspace_ready().await;
    let _workspace_guard = state.workspace_mutation.lock().await;
    let prepared = prepare_connection(request, Vec::new())?;
    let number = *state.next_connection_id.read().await;
    let next_id = number
        .checked_add(1)
        .ok_or_else(|| "连接 ID 已耗尽,无法新建连接".to_string())?;
    let pending = materialize_connection(format!("conn_{number}"), prepared).await;
    let info = pending.info.clone();
    let activation = ConnectionActivation {
        id: pending.id.clone(),
        state_rx: pending.state_rx,
        flush_rx: pending.flush_rx,
    };

    {
        let mut counter = state.next_connection_id.write().await;
        let mut connections = state.connections.write().await;
        if connections.contains_key(&pending.id) {
            return Err(format!("connection {} already exists", pending.id));
        }
        connections.insert(pending.id, pending.state);
        *counter = next_id;
    }

    // App-facing tasks start only after the connection is visible in the map.
    activate_connection(app_handle.clone(), activation);

    if let Err(error) = persist_workspace(&state, &app_handle).await {
        log::warn!("failed to persist master workspace after creating a connection: {error}");
    }

    Ok(info)
}

// `connection-state` events are emitted by the watcher spawned in
// `create_connection`, driven by the core's state channel. These commands
// therefore do not need to emit manually.

#[tauri::command]
pub async fn connect_master(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut connections = state.connections.write().await;
    let conn = connections
        .get_mut(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;

    conn.connect()
        .await
        .map_err(|e| format!("failed to connect: {}", e))
}

#[tauri::command]
pub async fn disconnect_master(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut connections = state.connections.write().await;
    let conn = connections
        .get_mut(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;

    conn.disconnect()
        .await
        .map_err(|e| format!("failed to disconnect: {}", e))
}

#[tauri::command]
pub async fn delete_connection(
    state: State<'_, AppState>,
    app_handle: AppHandle,
    id: String,
) -> Result<(), String> {
    state.wait_workspace_ready().await;
    let _workspace_guard = state.workspace_mutation.lock().await;
    let mut conn_state = {
        let mut connections = state.connections.write().await;
        connections
            .remove(&id)
            .ok_or_else(|| format!("connection {} not found", id))?
    };
    if let Err(error) = persist_workspace(&state, &app_handle).await {
        log::warn!("failed to persist master workspace after deleting a connection: {error}");
    }
    // Disconnect + drop the per-connection caches (15k+ point HashMap, log
    // buffer, receiver task) off the Tauri command thread. disconnect() has a
    // 2s internal timeout, so the spawned task can't leak.
    tokio::spawn(async move {
        let _ = conn_state.connection.disconnect().await;
    });
    Ok(())
}

#[tauri::command]
pub async fn list_connections(
    state: State<'_, AppState>,
) -> Result<Vec<ConnectionInfo>, String> {
    state.wait_workspace_ready().await;
    let connections = state.connections.read().await;
    let mut result = Vec::new();

    for (id, conn_state) in connections.iter() {
        // Live connections already hold normalized config; no timing
        // corrections to report on a steady-state list.
        result.push(ConnectionInfo::from_config(
            id.clone(),
            format!("{:?}", conn_state.connection.state()),
            conn_state.common_addresses.clone(),
            &conn_state.connection.config,
            Vec::new(),
        ));
    }

    result.sort_by_key(|connection| {
        connection
            .id
            .strip_prefix("conn_")
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(u32::MAX)
    });

    Ok(result)
}

// ---------------------------------------------------------------------------
// IEC 104 Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn send_interrogation(
    state: State<'_, AppState>,
    id: String,
    common_address: u16,
    cot: Option<u8>,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;

    conn.connection
        .send_interrogation_with_qoi(common_address, None, cot)
        .await
        .map_err(|e| format!("failed to send GI: {}", e))
}

/// 发送停止激活(COT=8)总召唤,取消进行中的 GI 周期。slave 回 COT=9 并停止上送。
#[tauri::command]
pub async fn send_interrogation_deactivation(
    state: State<'_, AppState>,
    id: String,
    common_address: u16,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;

    conn.connection
        .send_interrogation_deactivation(common_address)
        .await
        .map_err(|e| format!("failed to send GI deactivation: {}", e))
}

#[tauri::command]
pub async fn send_clock_sync(
    state: State<'_, AppState>,
    id: String,
    common_address: u16,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;

    conn.connection
        .send_clock_sync(common_address)
        .await
        .map_err(|e| format!("failed to send clock sync: {}", e))
}

#[tauri::command]
pub async fn send_counter_read(
    state: State<'_, AppState>,
    id: String,
    common_address: u16,
    cot: Option<u8>,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;

    conn.connection
        .send_counter_read_with_qcc(common_address, None, cot)
        .await
        .map_err(|e| format!("failed to send counter read: {}", e))
}

/// 发送停止激活(COT=8)计数量召唤,取消进行中的累计量扫描。slave 回 COT=9 并停止上送。
#[tauri::command]
pub async fn send_counter_read_deactivation(
    state: State<'_, AppState>,
    id: String,
    common_address: u16,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;

    conn.connection
        .send_counter_read_deactivation(common_address)
        .await
        .map_err(|e| format!("failed to send counter read deactivation: {}", e))
}

#[tauri::command]
pub async fn send_broadcast_gi(
    state: State<'_, AppState>,
    id: String,
    cot: Option<u8>,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;
    let bcast = conn.connection.config().broadcast_address;
    conn.connection
        .send_interrogation_with_qoi(bcast, None, cot)
        .await
        .map_err(|e| format!("failed to send broadcast GI: {}", e))
}

#[tauri::command]
pub async fn send_broadcast_clock_sync(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;
    let bcast = conn.connection.config().broadcast_address;
    conn.connection
        .send_clock_sync(bcast)
        .await
        .map_err(|e| format!("failed to send broadcast clock sync: {}", e))
}

#[tauri::command]
pub async fn send_broadcast_counter_read(
    state: State<'_, AppState>,
    id: String,
    cot: Option<u8>,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;
    let bcast = conn.connection.config().broadcast_address;
    conn.connection
        .send_counter_read_with_qcc(bcast, None, cot)
        .await
        .map_err(|e| format!("failed to send broadcast counter read: {}", e))
}

/// 广播停止激活(COT=8)总召唤:对广播地址取消进行中的 GI。slave 回 COT=9 并停止上送。
#[tauri::command]
pub async fn send_broadcast_gi_deactivation(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;
    let bcast = conn.connection.config().broadcast_address;
    conn.connection
        .send_interrogation_deactivation(bcast)
        .await
        .map_err(|e| format!("failed to send broadcast GI deactivation: {}", e))
}

/// 广播停止激活(COT=8)计数量召唤:对广播地址取消进行中的累计量扫描。
#[tauri::command]
pub async fn send_broadcast_counter_read_deactivation(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;
    let bcast = conn.connection.config().broadcast_address;
    conn.connection
        .send_counter_read_deactivation(bcast)
        .await
        .map_err(|e| format!("failed to send broadcast counter read deactivation: {}", e))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ControlCommandRequest {
    pub connection_id: String,
    pub ioa: u32,
    pub common_address: u16,
    pub command_type: String,
    pub value: String,
    pub select: Option<bool>,
    /// QU (single/double/step, occupies bits 2..6 of the command byte) or QL (setpoint, bits 0..6 of QOS).
    /// Bitstring(51) ignores this field.
    pub qualifier: Option<u8>,
    /// Cause Of Transmission. Defaults to 6 (Activation).
    pub cot: Option<u8>,
    /// 32-bit payload for C_BO_NA_1 (51). Required when command_type == "bitstring".
    pub bitstring: Option<u32>,
    /// 控制模式: "execute" | "select" | "sbo"。缺省时回退到旧 `select` 语义
    /// (select==Some(true) → sbo,否则 execute)。
    pub control_mode: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RawApduRequest {
    pub connection_id: String,
    pub hex_payload: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlMode {
    /// 仅执行:单发一条 S/E=0 的执行帧,激活时等待执行确认。
    Execute,
    /// 仅选择:单发一条 S/E=1 的选择帧,不自动跟发执行帧(供调试用)。
    Select,
    /// 自动两步 (Select-Before-Operate):发选择帧→等 ACT_CON→发执行帧→等 ACT_CON。
    Sbo,
}

/// 解析控制模式。`control_mode` 优先;缺省时回退旧 `select` 字段语义。
/// 未知的 `control_mode` 字符串也走回退分支(宽容处理)。
fn resolve_control_mode(control_mode: Option<&str>, select: Option<bool>) -> ControlMode {
    match control_mode {
        Some("select") => ControlMode::Select,
        Some("sbo") => ControlMode::Sbo,
        Some("execute") => ControlMode::Execute,
        _ => {
            if select == Some(true) {
                ControlMode::Sbo
            } else {
                ControlMode::Execute
            }
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct RawSendResult {
    pub sent_hex: String,
    pub byte_len: usize,
    pub timestamp: String,
}

// Validate before the frame builders narrow the IOA to three bytes or mask
// qualifiers. Both direct and select-before-operate use this boundary.
fn validate_control_request(request: &ControlCommandRequest) -> Result<(), String> {
    if request.ioa > 0xFF_FFFF {
        return Err("IOA 超出范围 (0..16777215)".into());
    }
    if !(1..=65534).contains(&request.common_address) {
        return Err("CA 超出范围 (1..65534)".into());
    }
    if request.cot.is_some_and(|cot| cot > 63) {
        return Err("COT 超出范围 (0..63)".into());
    }
    let qualifier = request.qualifier.unwrap_or_default();
    match request.command_type.as_str() {
        "single" | "double" | "step" if qualifier > 31 => Err("QU 超出范围 (0..31)".into()),
        "setpoint_normalized" | "setpoint_scaled" | "setpoint_float" if qualifier > 127 => {
            Err("QL 超出范围 (0..127)".into())
        }
        "setpoint_float" if !request.value.parse::<f32>().is_ok_and(f32::is_finite) => {
            Err("浮点设定值必须是有限的 32 位浮点数".into())
        }
        _ => Ok(()),
    }
}

fn control_bitstring(request: &ControlCommandRequest) -> Result<u32, String> {
    // Older callers can send either field. If both are present, never allow
    // an unsigned conversion in the UI to silently change the entered value.
    if request.value.trim().is_empty() {
        return request.bitstring.ok_or_else(|| "位串不能为空".into());
    }
    let value = parse_u32_value(&request.value).ok_or("位串超出范围 (0..4294967295)")?;
    if request.bitstring.is_some_and(|bits| bits != value) {
        return Err("位串值与输入不一致".into());
    }
    Ok(value)
}

#[tauri::command]
pub async fn send_control_command(
    state: State<'_, AppState>,
    request: ControlCommandRequest,
) -> Result<ControlResult, String> {
    validate_control_request(&request)?;
    let t0 = std::time::Instant::now();
    let connections = state.connections.read().await;
    let t_lock = t0.elapsed();
    let conn = connections
        .get(&request.connection_id)
        .ok_or_else(|| format!("connection {} not found", request.connection_id))?;

    let mode = resolve_control_mode(request.control_mode.as_deref(), request.select);
    let ca = request.common_address;
    let ioa = request.ioa;
    let qu = request.qualifier.unwrap_or_default();
    let cot = request.cot.unwrap_or(6);

    eprintln!(
        "[send_control_command] enter type={} ioa={} ca={} mode={:?} | connections_read_lock={}ms",
        request.command_type, ioa, ca, mode, t_lock.as_millis()
    );

    // Single-frame modes never add another command. Activation/deactivation
    // waits for the peer confirmation; custom causes report only "sent".
    if mode != ControlMode::Sbo {
        use iec104sim_core::log_entry::{DetailEvent, FrameLabel};
        let sel = mode == ControlMode::Select;
        let (frame, label, kind, value) = match request.command_type.as_str() {
            "single" => {
                let value = parse_bool(&request.value)?;
                (build_control_frames_single(ca, ioa, value, sel, qu, cot), FrameLabel::SingleCommand,
                 "single_command", serde_json::json!(value))
            }
            "double" => {
                let value = request.value.parse::<u8>().map_err(|e| e.to_string())?;
                (build_control_frames_double(ca, ioa, value, sel, qu, cot), FrameLabel::DoubleCommand,
                 "double_command", serde_json::json!(value))
            }
            "step" => {
                let value = request.value.parse::<u8>().map_err(|e| e.to_string())?;
                (build_control_frames_step(ca, ioa, value, sel, qu, cot), FrameLabel::StepCommand,
                 "step_command", serde_json::json!(value))
            }
            "setpoint_normalized" => {
                let value = request.value.parse::<i16>().map_err(|e| e.to_string())?;
                (build_control_frames_setpoint_norm(ca, ioa, value, sel, qu, cot), FrameLabel::SetpointNormalized,
                 "setpoint_normalized", serde_json::json!(value))
            }
            "setpoint_scaled" => {
                let value = request.value.parse::<i16>().map_err(|e| e.to_string())?;
                (build_control_frames_setpoint_scaled(ca, ioa, value, sel, qu, cot), FrameLabel::SetpointScaled,
                 "setpoint_scaled", serde_json::json!(value))
            }
            "setpoint_float" => {
                let value = request.value.parse::<f32>().map_err(|e| e.to_string())?;
                (build_control_frames_setpoint_float(ca, ioa, value, sel, qu, cot), FrameLabel::SetpointFloat,
                 "setpoint_float", serde_json::json!(value))
            }
            "bitstring" => {
                if sel {
                    return Err("位串命令 (C_BO_NA_1) 无 S/E 位,不支持「仅选择」,请改用「仅执行」".to_string());
                }
                let value = control_bitstring(&request)?;
                (build_control_frame_bitstring(ca, ioa, value, cot), FrameLabel::Bitstring,
                 "bitstring_command", serde_json::json!(value))
            }
            _ => return Err(format!("unknown command type: {}", request.command_type)),
        };
        let detail = format!("{} IOA={} val={} sel={} COT={}", request.command_type, ioa, value, sel, cot);
        let event = DetailEvent {
            kind: kind.to_string(),
            payload: serde_json::json!({ "ioa": ioa, "val": value, "select": sel, "qu": qu, "ql": qu, "cot": cot }),
        };
        return conn.connection.send_control_frame_with_confirmation(frame, &detail, label, ca, Some(event))
            .await.map_err(|e| e.to_string());
    }

    // SbO mode: delegate to send_control_with_sbo_event
    use iec104sim_core::log_entry::{DetailEvent, FrameLabel};

    match request.command_type.as_str() {
        "single" => {
            let value = parse_bool(&request.value)?;
            let select_frame = build_control_frames_single(ca, ioa, value, true, qu, cot);
            let execute_frame = build_control_frames_single(ca, ioa, value, false, qu, cot);
            let event = DetailEvent {
                kind: "single_command".to_string(),
                payload: serde_json::json!({ "ioa": ioa, "val": value, "qu": qu, "cot": cot }),
            };
            conn.connection.send_control_with_sbo_event(
                select_frame, execute_frame, ioa,
                &format!("单点命令 IOA={} val={} QU={} COT={}", ioa, value, qu, cot),
                FrameLabel::SingleCommand, ca, Some(event),
            ).await.map_err(|e| format!("{}", e))
        }
        "double" => {
            let value = request.value.parse::<u8>().map_err(|e| format!("{}", e))?;
            let select_frame = build_control_frames_double(ca, ioa, value, true, qu, cot);
            let execute_frame = build_control_frames_double(ca, ioa, value, false, qu, cot);
            let event = DetailEvent {
                kind: "double_command".to_string(),
                payload: serde_json::json!({ "ioa": ioa, "val": value, "qu": qu, "cot": cot }),
            };
            conn.connection.send_control_with_sbo_event(
                select_frame, execute_frame, ioa,
                &format!("双点命令 IOA={} val={} QU={} COT={}", ioa, value, qu, cot),
                FrameLabel::DoubleCommand, ca, Some(event),
            ).await.map_err(|e| format!("{}", e))
        }
        "step" => {
            let value = request.value.parse::<u8>().map_err(|e| format!("{}", e))?;
            let select_frame = build_control_frames_step(ca, ioa, value, true, qu, cot);
            let execute_frame = build_control_frames_step(ca, ioa, value, false, qu, cot);
            let event = DetailEvent {
                kind: "step_command".to_string(),
                payload: serde_json::json!({ "ioa": ioa, "val": value, "qu": qu, "cot": cot }),
            };
            conn.connection.send_control_with_sbo_event(
                select_frame, execute_frame, ioa,
                &format!("步调节命令 IOA={} val={} QU={} COT={}", ioa, value, qu, cot),
                FrameLabel::StepCommand, ca, Some(event),
            ).await.map_err(|e| format!("{}", e))
        }
        "setpoint_normalized" => {
            let value = request.value.parse::<i16>().map_err(|e| format!("{}", e))?;
            let select_frame = build_control_frames_setpoint_norm(ca, ioa, value, true, qu, cot);
            let execute_frame = build_control_frames_setpoint_norm(ca, ioa, value, false, qu, cot);
            let event = DetailEvent {
                kind: "setpoint_normalized".to_string(),
                payload: serde_json::json!({ "ioa": ioa, "val": value, "ql": qu, "cot": cot }),
            };
            conn.connection.send_control_with_sbo_event(
                select_frame, execute_frame, ioa,
                &format!("归一化设定值 IOA={} val={} QL={} COT={}", ioa, value, qu, cot),
                FrameLabel::SetpointNormalized, ca, Some(event),
            ).await.map_err(|e| format!("{}", e))
        }
        "setpoint_scaled" => {
            let value = request.value.parse::<i16>().map_err(|e| format!("{}", e))?;
            let select_frame = build_control_frames_setpoint_scaled(ca, ioa, value, true, qu, cot);
            let execute_frame = build_control_frames_setpoint_scaled(ca, ioa, value, false, qu, cot);
            let event = DetailEvent {
                kind: "setpoint_scaled".to_string(),
                payload: serde_json::json!({ "ioa": ioa, "val": value, "ql": qu, "cot": cot }),
            };
            conn.connection.send_control_with_sbo_event(
                select_frame, execute_frame, ioa,
                &format!("标度化设定值 IOA={} val={} QL={} COT={}", ioa, value, qu, cot),
                FrameLabel::SetpointScaled, ca, Some(event),
            ).await.map_err(|e| format!("{}", e))
        }
        "setpoint_float" => {
            let value = request.value.parse::<f32>().map_err(|e| format!("{}", e))?;
            let select_frame = build_control_frames_setpoint_float(ca, ioa, value, true, qu, cot);
            let execute_frame = build_control_frames_setpoint_float(ca, ioa, value, false, qu, cot);
            let event = DetailEvent {
                kind: "setpoint_float".to_string(),
                payload: serde_json::json!({ "ioa": ioa, "val": value, "ql": qu, "cot": cot }),
            };
            conn.connection.send_control_with_sbo_event(
                select_frame, execute_frame, ioa,
                &format!("浮点设定值 IOA={} val={:.3} QL={} COT={}", ioa, value, qu, cot),
                FrameLabel::SetpointFloat, ca, Some(event),
            ).await.map_err(|e| format!("{}", e))
        }
        "bitstring" => {
            // C_BO_NA_1 has no SbO bit; treat select-mode requests as direct execute with a clear error.
            Err("位串命令 (C_BO_NA_1) 不支持 选择-执行 模式,请关闭 SbO 后再发送".to_string())
        }
        _ => Err(format!("unknown command type: {}", request.command_type)),
    }
}

fn parse_u32_value(s: &str) -> Option<u32> {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(rest, 16).ok()
    } else {
        s.parse::<u32>().ok()
    }
}

#[tauri::command]
pub async fn send_raw_apdu(
    state: State<'_, AppState>,
    request: RawApduRequest,
) -> Result<RawSendResult, String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&request.connection_id)
        .ok_or_else(|| format!("connection {} not found", request.connection_id))?;

    let bytes = parse_hex_payload(&request.hex_payload)?;
    if bytes.len() < 6 {
        return Err(format!(
            "APDU 长度过短 ({} 字节),至少需要 6 字节(STARTBYTE+LEN+4 字节控制域)",
            bytes.len()
        ));
    }
    if bytes[0] != 0x68 {
        return Err(format!(
            "APDU 起始字节应为 0x68,实际为 0x{:02X}",
            bytes[0]
        ));
    }
    let declared_len = bytes[1] as usize;
    let expected_total = declared_len + 2;
    if expected_total != bytes.len() {
        return Err(format!(
            "APDU 长度字段不匹配: LEN={} (期望总长 {}),实际总长 {}",
            declared_len, expected_total, bytes.len()
        ));
    }

    conn.connection
        .send_raw_apdu(bytes.clone())
        .await
        .map_err(|e| format!("发送失败: {}", e))?;

    Ok(RawSendResult {
        sent_hex: bytes
            .iter()
            .map(|b| format!("{:02X}", b))
            .collect::<Vec<_>>()
            .join(" "),
        byte_len: bytes.len(),
        timestamp: chrono::Local::now().format("%H:%M:%S%.3f").to_string(),
    })
}

fn parse_hex_payload(s: &str) -> Result<Vec<u8>, String> {
    let mut compact = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_hexdigit() {
            compact.push(c);
        } else if c.is_whitespace() || c == ',' || c == '-' || c == ':' {
            continue;
        } else {
            return Err(format!("十六进制串包含非法字符 '{}'", c));
        }
    }
    if compact.is_empty() {
        return Err("十六进制串为空".to_string());
    }
    if compact.len() % 2 != 0 {
        return Err(format!("十六进制位数为奇数 ({} 位),需为偶数", compact.len()));
    }
    let mut out = Vec::with_capacity(compact.len() / 2);
    for i in (0..compact.len()).step_by(2) {
        let byte = u8::from_str_radix(&compact[i..i + 2], 16)
            .map_err(|e| format!("解析字节 '{}' 失败: {}", &compact[i..i + 2], e))?;
        out.push(byte);
    }
    Ok(out)
}

fn parse_bool(s: &str) -> Result<bool, String> {
    match s {
        "1" | "true" | "ON" => Ok(true),
        "0" | "false" | "OFF" => Ok(false),
        _ => s.parse::<bool>().map_err(|_| format!("invalid bool: {}", s)),
    }
}

// Frame builders for SbO (need raw frames before SSN/RSN patching)
fn build_control_frames_single(ca: u16, ioa: u32, value: bool, select: bool, qu: u8, cot: u8) -> Vec<u8> {
    let ca_bytes = ca.to_le_bytes();
    let ioa_bytes = ioa.to_le_bytes();
    let mut sco = (qu & 0x1F) << 2;
    if value { sco |= 0x01; }
    if select { sco |= 0x80; }
    vec![0x68, 0x0E, 0x00, 0x00, 0x00, 0x00, 45, 0x01, cot, 0x00,
         ca_bytes[0], ca_bytes[1], ioa_bytes[0], ioa_bytes[1], ioa_bytes[2], sco]
}

fn build_control_frames_double(ca: u16, ioa: u32, value: u8, select: bool, qu: u8, cot: u8) -> Vec<u8> {
    let ca_bytes = ca.to_le_bytes();
    let ioa_bytes = ioa.to_le_bytes();
    let mut dco = (value & 0x03) | ((qu & 0x1F) << 2);
    if select { dco |= 0x80; }
    vec![0x68, 0x0E, 0x00, 0x00, 0x00, 0x00, 46, 0x01, cot, 0x00,
         ca_bytes[0], ca_bytes[1], ioa_bytes[0], ioa_bytes[1], ioa_bytes[2], dco]
}

fn build_control_frames_step(ca: u16, ioa: u32, value: u8, select: bool, qu: u8, cot: u8) -> Vec<u8> {
    let ca_bytes = ca.to_le_bytes();
    let ioa_bytes = ioa.to_le_bytes();
    let mut rco = (value & 0x03) | ((qu & 0x1F) << 2);
    if select { rco |= 0x80; }
    vec![0x68, 0x0E, 0x00, 0x00, 0x00, 0x00, 47, 0x01, cot, 0x00,
         ca_bytes[0], ca_bytes[1], ioa_bytes[0], ioa_bytes[1], ioa_bytes[2], rco]
}

fn build_control_frames_setpoint_norm(ca: u16, ioa: u32, value: i16, select: bool, ql: u8, cot: u8) -> Vec<u8> {
    let ca_bytes = ca.to_le_bytes();
    let ioa_bytes = ioa.to_le_bytes();
    let nva_bytes = value.to_le_bytes();
    let mut qos = ql & 0x7F;
    if select { qos |= 0x80; }
    vec![0x68, 0x10, 0x00, 0x00, 0x00, 0x00, 48, 0x01, cot, 0x00,
         ca_bytes[0], ca_bytes[1], ioa_bytes[0], ioa_bytes[1], ioa_bytes[2],
         nva_bytes[0], nva_bytes[1], qos]
}

fn build_control_frames_setpoint_scaled(ca: u16, ioa: u32, value: i16, select: bool, ql: u8, cot: u8) -> Vec<u8> {
    let ca_bytes = ca.to_le_bytes();
    let ioa_bytes = ioa.to_le_bytes();
    let sva_bytes = value.to_le_bytes();
    let mut qos = ql & 0x7F;
    if select { qos |= 0x80; }
    vec![0x68, 0x10, 0x00, 0x00, 0x00, 0x00, 49, 0x01, cot, 0x00,
         ca_bytes[0], ca_bytes[1], ioa_bytes[0], ioa_bytes[1], ioa_bytes[2],
         sva_bytes[0], sva_bytes[1], qos]
}

fn build_control_frames_setpoint_float(ca: u16, ioa: u32, value: f32, select: bool, ql: u8, cot: u8) -> Vec<u8> {
    let ca_bytes = ca.to_le_bytes();
    let ioa_bytes = ioa.to_le_bytes();
    let val_bytes = value.to_le_bytes();
    let mut qos = ql & 0x7F;
    if select { qos |= 0x80; }
    vec![0x68, 0x12, 0x00, 0x00, 0x00, 0x00, 50, 0x01, cot, 0x00,
         ca_bytes[0], ca_bytes[1], ioa_bytes[0], ioa_bytes[1], ioa_bytes[2],
         val_bytes[0], val_bytes[1], val_bytes[2], val_bytes[3], qos]
}

fn build_control_frame_bitstring(ca: u16, ioa: u32, value: u32, cot: u8) -> Vec<u8> {
    let mut frame = vec![0x68, 0x11, 0, 0, 0, 0, 51, 1, cot, 0];
    frame.extend_from_slice(&ca.to_le_bytes());
    frame.extend_from_slice(&ioa.to_le_bytes()[..3]);
    frame.extend_from_slice(&value.to_le_bytes());
    frame
}

// ---------------------------------------------------------------------------
// Data Commands
// ---------------------------------------------------------------------------

/// 主站侧把归一化值显示为线上原始 NVA 整数 (-32768..32767)，而非 [-1,1) 小数。
/// `round(value * 32767)` 可无损还原原始 NVA：f32 往返误差 < 0.002，远小于 0.5。
fn normalized_raw_string(value: f32) -> String {
    ((value * 32767.0).round() as i16).to_string()
}

fn point_to_info(ca: u16, p: &iec104sim_core::data_point::DataPoint) -> ReceivedDataPointInfo {
    ReceivedDataPointInfo {
        ioa: p.ioa,
        common_address: ca,
        asdu_type: p.asdu_type.name().to_string(),
        asdu_type_id: p.asdu_type as u8,
        category: p.asdu_type.category().key().to_string(),
        value: match &p.value {
            iec104sim_core::data_point::DataPointValue::Normalized { value } => normalized_raw_string(*value),
            _ => p.value.display(),
        },
        quality_ov: p.quality.ov,
        quality_bl: p.quality.bl,
        quality_sb: p.quality.sb,
        quality_nt: p.quality.nt,
        quality_iv: p.quality.iv,
        timestamp: p.timestamp.map(|t| t.with_timezone(&chrono::Local).format("%H:%M:%S%.3f").to_string()),
        update_seq: p.update_seq,
    }
}

#[tauri::command]
pub async fn get_received_data(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<ReceivedDataPointInfo>, String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;

    let data = conn.connection.received_data.read().await;
    let result: Vec<ReceivedDataPointInfo> = data
        .all_sorted()
        .iter()
        .map(|(ca, p)| point_to_info(*ca, p))
        .collect();

    Ok(result)
}

#[tauri::command]
pub async fn get_received_data_since(
    state: State<'_, AppState>,
    id: String,
    since_seq: u64,
) -> Result<IncrementalDataResponse, String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&id)
        .ok_or_else(|| format!("connection {} not found", id))?;

    let data = conn.connection.received_data.read().await;
    let points: Vec<ReceivedDataPointInfo> = data
        .changed_since(since_seq)
        .iter()
        .map(|(ca, p)| point_to_info(*ca, p))
        .collect();

    Ok(IncrementalDataResponse {
        seq: data.current_seq(),
        total_count: data.total_len(),
        points,
    })
}

// ---------------------------------------------------------------------------
// Log Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_communication_logs(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<Vec<LogEntry>, String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&connection_id)
        .ok_or_else(|| format!("connection {} not found", connection_id))?;
    Ok(conn.log_collector.get_all().await)
}

#[tauri::command]
pub async fn clear_communication_logs(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&connection_id)
        .ok_or_else(|| format!("connection {} not found", connection_id))?;
    conn.log_collector.clear().await;
    Ok(())
}

#[tauri::command]
pub async fn set_logging_enabled(
    state: State<'_, AppState>,
    connection_id: String,
    enabled: bool,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&connection_id)
        .ok_or_else(|| format!("connection {} not found", connection_id))?;
    conn.log_collector.set_enabled(enabled);
    Ok(())
}

#[tauri::command]
pub async fn export_logs_csv(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<String, String> {
    let connections = state.connections.read().await;
    let conn = connections
        .get(&connection_id)
        .ok_or_else(|| format!("connection {} not found", connection_id))?;
    Ok(conn.log_collector.export_csv().await)
}

fn selected_logs_csv(entries: Option<Vec<LogEntry>>) -> Option<String> {
    entries.map(|entries| LogCollector::export_entries_csv(&entries))
}

/// 将日志直接写入用户通过原生保存对话框选择的路径。WebView 中使用 Blob +
/// `<a download>` 在 Tauri/Windows WebView2 下不会可靠触发系统下载，因此文件写入
/// 必须由 Rust 后端完成。UTF-8 BOM 让 Windows Excel 能正确识别中英文详情。
#[tauri::command]
pub async fn save_logs_csv(
    state: State<'_, AppState>,
    connection_id: String,
    path: String,
    entries: Option<Vec<LogEntry>>,
) -> Result<(), String> {
    let csv = match selected_logs_csv(entries) {
        Some(csv) => csv,
        None => export_logs_csv(state, connection_id).await?,
    };
    std::fs::write(&path, format!("\u{FEFF}{csv}"))
        .map_err(|e| format!("写入 CSV 失败: {e}"))
}

// ---------------------------------------------------------------------------
// Tool Commands — frame parsing
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn parse_hex(data: String) -> Result<Vec<u8>, String> {
    iec104sim_core::tools::parse_hex_string(&data)
        .map_err(|e| format!("{}", e))
}

#[tauri::command]
pub fn parse_frame_full(data: String) -> Result<iec104sim_core::decode::ParsedFrame, String> {
    let bytes = iec104sim_core::tools::parse_hex_string(&data)
        .map_err(|e| format!("{}", e))?;
    iec104sim_core::decode::parse_frame_full(&bytes)
}

// ---------------------------------------------------------------------------
// Config file save/open
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn save_config(
    state: State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    state.wait_workspace_ready().await;
    let json = serialize_workspace(&state, true).await?;
    std::fs::write(&path, json).map_err(|e| format!("写入文件失败: {e}"))
}

async fn serialize_workspace(state: &AppState, include_snapshot: bool) -> Result<String, String> {
    use iec104sim_core::config::{MasterConnectionConfig, MasterSnapshotPoint};

    let connections = state.connections.read().await;
    let mut ordered: Vec<_> = connections.iter().collect();
    ordered.sort_by_key(|(id, _)| {
        id.strip_prefix("conn_")
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(u32::MAX)
    });

    let mut out = Vec::with_capacity(ordered.len());
    for (_id, cs) in ordered {
        let cfg = &cs.connection.config;
        let snapshot = if include_snapshot {
            let data = cs.connection.received_data.read().await;
            data.all_sorted()
                .into_iter()
                .map(|(ca, point)| MasterSnapshotPoint {
                    ca,
                    point: point.clone(),
                })
                .collect()
        } else {
            Vec::new()
        };
        out.push(MasterConnectionConfig {
            target_address: cfg.target_address.clone(),
            port: cfg.port,
            common_addresses: cs.common_addresses.clone(),
            timeout_ms: cfg.timeout_ms,
            t0: cfg.t0,
            channel_retry_s: cfg.channel_retry_s,
            t1: cfg.t1,
            t2: cfg.t2,
            t3: cfg.t3,
            k: cfg.k,
            w: cfg.w,
            default_qoi: cfg.default_qoi,
            default_qcc: cfg.default_qcc,
            interrogate_period_s: cfg.interrogate_period_s,
            counter_interrogate_period_s: cfg.counter_interrogate_period_s,
            use_tls: cfg.tls.enabled,
            ca_file: cfg.tls.ca_file.clone(),
            cert_file: cfg.tls.cert_file.clone(),
            key_file: cfg.tls.key_file.clone(),
            accept_invalid_certs: cfg.tls.accept_invalid_certs,
            tls_version: tls_version_str(cfg.tls.version).to_string(),
            socks5: cfg.socks5.clone(),
            broadcast_address: Some(cfg.broadcast_address),
            snapshot,
        });
    }
    MasterConfigFile::new(out).to_json()
}

async fn persist_workspace(state: &AppState, app_handle: &AppHandle) -> Result<(), String> {
    let _persistence_guard = state.persistence_mutation.lock().await;
    // Automatic persistence stores connection definitions only. Received point
    // snapshots can be large and remain an explicit Save Config feature.
    let json = serialize_workspace(state, false).await?;
    let store = app_handle
        .store(WORKSPACE_STORE_FILE)
        .map_err(|error| format!("打开工作区存储失败: {error}"))?;
    store.set(WORKSPACE_STORE_KEY, serde_json::Value::String(json));
    store
        .save()
        .map_err(|error| format!("保存工作区失败: {error}"))
}

pub(crate) async fn restore_persisted_workspace(app_handle: AppHandle) -> Result<(), String> {
    let store = app_handle
        .store(WORKSPACE_STORE_FILE)
        .map_err(|error| format!("打开工作区存储失败: {error}"))?;
    let Some(content) = store
        .get(WORKSPACE_STORE_KEY)
        .and_then(|value| value.as_str().map(str::to_owned))
    else {
        return Ok(());
    };

    let state: State<'_, AppState> = app_handle.state();
    let outcome = replace_config_contents_impl(&state, &content).await?;
    for activation in outcome.activations {
        activate_connection(app_handle.clone(), activation);
    }
    retire_connections(outcome.retired).await;

    if !outcome.corrected_events.is_empty() {
        let _ = app_handle.emit("config-timing-corrected", &outcome.corrected_events);
    }
    log::info!("restored {} persisted master connection(s)", outcome.imported);
    Ok(())
}

fn prepare_import_connections(file: MasterConfigFile) -> Result<Vec<PreparedConnection>, String> {
    file.connections
        .into_iter()
        .enumerate()
        .map(|(index, conn)| {
            let snapshot = conn.snapshot;
            let socks5 = conn.socks5;
            let request = CreateConnectionRequest {
                target_address: conn.target_address,
                port: conn.port,
                common_addresses: Some(conn.common_addresses),
                common_address: None,
                timeout_ms: Some(conn.timeout_ms),
                use_socks5: Some(socks5.enabled),
                socks5_proxy_address: Some(socks5.proxy_address),
                socks5_proxy_port: Some(socks5.proxy_port),
                socks5_username: Some(socks5.username),
                socks5_password: Some(socks5.password),
                socks5_remote_dns: Some(socks5.remote_dns),
                use_tls: Some(conn.use_tls),
                ca_file: Some(conn.ca_file),
                cert_file: Some(conn.cert_file),
                key_file: Some(conn.key_file),
                accept_invalid_certs: Some(conn.accept_invalid_certs),
                tls_version: Some(conn.tls_version),
                t0: Some(conn.t0),
                channel_retry_s: Some(conn.channel_retry_s),
                t1: Some(conn.t1),
                t2: Some(conn.t2),
                t3: Some(conn.t3),
                k: Some(conn.k),
                w: Some(conn.w),
                default_qoi: Some(conn.default_qoi),
                default_qcc: Some(conn.default_qcc),
                interrogate_period_s: Some(conn.interrogate_period_s),
                counter_interrogate_period_s: Some(conn.counter_interrogate_period_s),
                broadcast_address: conn.broadcast_address,
            };
            prepare_connection(request, snapshot)
                .map_err(|error| format!("配置中的第 {} 个连接无效: {error}", index + 1))
        })
        .collect()
}

async fn replace_config_contents_impl(
    state: &AppState,
    content: &str,
) -> Result<ReplacementOutcome, String> {
    let file = MasterConfigFile::from_json(content)?;
    // Prepare the whole file first. No runtime object, ID, or live state is
    // changed unless every connection validates successfully.
    let prepared = prepare_import_connections(file)?;
    replace_connections_impl(state, prepared).await
}

#[tauri::command]
pub async fn load_config(
    state: State<'_, AppState>,
    app_handle: AppHandle,
    path: String,
) -> Result<usize, String> {
    state.wait_workspace_ready().await;
    let content = std::fs::read_to_string(&path).map_err(|e| format!("读取文件失败: {e}"))?;
    let outcome = replace_config_contents_impl(&state, &content).await?;
    let ReplacementOutcome {
        imported,
        activations,
        retired,
        corrected_events,
    } = outcome;

    // Watchers become observable only after the complete new map is live.
    for activation in activations {
        activate_connection(app_handle.clone(), activation);
    }
    // Old IDs are never reused, so a retiring supervisor that is already
    // sleeping cannot wake up and accidentally reconnect a new connection.
    retire_connections(retired).await;

    // Surface any import-time timing corrections so the user knows the loaded
    // config was adjusted to satisfy the IEC 104 invariants.
    if !corrected_events.is_empty() {
        let _ = app_handle.emit("config-timing-corrected", &corrected_events);
    }
    if let Err(error) = persist_workspace(&state, &app_handle).await {
        log::warn!("failed to persist master workspace after loading a config: {error}");
    }
    Ok(imported)
}

/// Payload for the `config-timing-corrected` event emitted by `load_config`.
#[derive(Clone, serde::Serialize)]
struct TimingCorrectedEvent {
    target_address: String,
    corrections: Vec<iec104sim_core::timing::TimingCorrection>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use iec104sim_core::config::MasterConnectionConfig;
    use iec104sim_core::data_point::DataPoint;
    use iec104sim_core::types::AsduTypeId;

    fn config_connection(
        target_address: &str,
        snapshot: Vec<MasterSnapshotPoint>,
    ) -> MasterConnectionConfig {
        MasterConnectionConfig {
            target_address: target_address.to_string(),
            port: 2404,
            common_addresses: vec![1],
            timeout_ms: 3000,
            t0: 30,
            channel_retry_s: 5,
            t1: 15,
            t2: 10,
            t3: 20,
            k: 12,
            w: 8,
            default_qoi: 20,
            default_qcc: 5,
            interrogate_period_s: 0,
            counter_interrogate_period_s: 0,
            use_tls: false,
            ca_file: String::new(),
            cert_file: String::new(),
            key_file: String::new(),
            accept_invalid_certs: false,
            tls_version: "auto".to_string(),
            socks5: Socks5Config::default(),
            broadcast_address: None,
            snapshot,
        }
    }

    async fn replace_file(
        state: &AppState,
        file: MasterConfigFile,
    ) -> Result<ReplacementOutcome, String> {
        replace_config_contents_impl(state, &file.to_json().unwrap()).await
    }

    #[tokio::test]
    async fn repeated_config_load_replaces_instead_of_appending_and_keeps_ids_monotonic() {
        let state = AppState::new();
        let file = MasterConfigFile::new(vec![
            config_connection("10.0.0.1", Vec::new()),
            config_connection("10.0.0.2", Vec::new()),
        ]);

        let first = replace_file(&state, file.clone()).await.unwrap();
        assert_eq!(first.imported, 2);
        assert!(first.retired.is_empty());
        assert_eq!(*state.next_connection_id.read().await, 3);
        {
            let connections = state.connections.read().await;
            assert_eq!(connections.len(), 2);
            assert!(connections.contains_key("conn_1"));
            assert!(connections.contains_key("conn_2"));
        }
        drop(first);

        let second = replace_file(&state, file).await.unwrap();
        assert_eq!(second.imported, 2);
        assert_eq!(second.retired.len(), 2);
        assert_eq!(*state.next_connection_id.read().await, 5);
        let connections = state.connections.read().await;
        assert_eq!(connections.len(), 2, "重复打开不得追加重复连接");
        assert!(connections.contains_key("conn_3"));
        assert!(connections.contains_key("conn_4"));
        assert!(!connections.contains_key("conn_1"));
        assert!(!connections.contains_key("conn_2"));
    }

    #[tokio::test]
    async fn invalid_config_preserves_live_workspace_and_next_id() {
        let state = AppState::new();
        let initial = replace_file(
            &state,
            MasterConfigFile::new(vec![config_connection("old.example", Vec::new())]),
        )
        .await
        .unwrap();
        drop(initial);

        let parse_error = replace_config_contents_impl(&state, "not json")
            .await
            .err()
            .expect("corrupt JSON must fail");
        assert!(parse_error.contains("解析失败"));

        let mut invalid_second = config_connection("bad.example", Vec::new());
        invalid_second.socks5.enabled = true;
        invalid_second.socks5.proxy_address.clear();
        let invalid_file = MasterConfigFile::new(vec![
            config_connection("would-have-been-first.example", Vec::new()),
            invalid_second,
        ]);
        let validation_error = replace_file(&state, invalid_file)
            .await
            .err()
            .expect("invalid second connection must reject the whole file");
        assert!(validation_error.contains("第 2 个连接"));

        assert_eq!(*state.next_connection_id.read().await, 2);
        let connections = state.connections.read().await;
        assert_eq!(connections.len(), 1);
        let old = connections.get("conn_1").expect("old workspace retained");
        assert_eq!(old.connection.config().target_address, "old.example");
    }

    #[tokio::test]
    async fn empty_config_clears_workspace_without_reusing_ids() {
        let state = AppState::new();
        let initial = replace_file(
            &state,
            MasterConfigFile::new(vec![
                config_connection("10.0.0.1", Vec::new()),
                config_connection("10.0.0.2", Vec::new()),
            ]),
        )
        .await
        .unwrap();
        drop(initial);

        let empty = replace_file(&state, MasterConfigFile::new(Vec::new()))
            .await
            .unwrap();
        assert_eq!(empty.imported, 0);
        assert_eq!(empty.retired.len(), 2);
        assert!(state.connections.read().await.is_empty());
        assert_eq!(
            *state.next_connection_id.read().await,
            3,
            "清空工作区也不得回退 ID"
        );
    }

    #[tokio::test]
    async fn replacement_restores_snapshot_before_commit() {
        let state = AppState::new();
        let point = DataPoint::new(100, AsduTypeId::MSpNa1);
        let outcome = replace_file(
            &state,
            MasterConfigFile::new(vec![config_connection(
                "snapshot.example",
                vec![MasterSnapshotPoint { ca: 7, point }],
            )]),
        )
        .await
        .unwrap();
        assert_eq!(outcome.imported, 1);
        assert_eq!(*state.next_connection_id.read().await, 2);

        let connections = state.connections.read().await;
        let connection = connections.get("conn_1").expect("imported connection");
        let data = connection.connection.received_data.read().await;
        let restored = data
            .ca_map(7)
            .and_then(|points| points.get(100, AsduTypeId::MSpNa1));
        assert!(restored.is_some(), "snapshot point must be live at commit");
    }

    #[tokio::test]
    async fn automatic_workspace_persistence_keeps_connections_but_omits_point_snapshots() {
        let state = AppState::new();
        let point = DataPoint::new(100, AsduTypeId::MSpNa1);
        let outcome = replace_file(
            &state,
            MasterConfigFile::new(vec![
                config_connection(
                    "first.example",
                    vec![MasterSnapshotPoint { ca: 7, point }],
                ),
                config_connection("second.example", Vec::new()),
            ]),
        )
        .await
        .unwrap();
        drop(outcome);

        let automatic = MasterConfigFile::from_json(
            &serialize_workspace(&state, false).await.unwrap(),
        )
        .unwrap();
        assert_eq!(automatic.connections.len(), 2);
        assert_eq!(automatic.connections[0].target_address, "first.example");
        assert_eq!(automatic.connections[1].target_address, "second.example");
        assert!(automatic
            .connections
            .iter()
            .all(|connection| connection.snapshot.is_empty()));

        let manual = MasterConfigFile::from_json(
            &serialize_workspace(&state, true).await.unwrap(),
        )
        .unwrap();
        assert_eq!(manual.connections[0].snapshot.len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn retire_connections_waits_for_disconnect_before_return() {
        use iec104sim_core::master::MasterState;
        use std::io::Read;
        use std::time::Duration;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let peer = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut buf = [0u8; 64];
            loop {
                match socket.read(&mut buf) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(error) => panic!("old peer did not close during replacement: {error}"),
                }
            }
        });

        let log_collector = Arc::new(LogCollector::new());
        let mut connection = MasterConnection::new(MasterConfig {
            target_address: "127.0.0.1".to_string(),
            port,
            ..MasterConfig::default()
        })
        .with_log_collector(log_collector.clone());
        let state_rx = connection.subscribe_state();
        connection.connect().await.unwrap();
        assert_eq!(*state_rx.borrow(), MasterState::Connected);

        let mut retired = HashMap::new();
        retired.insert(
            "conn_old".to_string(),
            MasterConnectionState {
                connection,
                log_collector,
                reconnect_enabled: false,
                common_addresses: vec![1],
            },
        );

        retire_connections(retired).await;
        assert_eq!(
            *state_rx.borrow(),
            MasterState::Disconnected,
            "retirement must finish disconnect before returning"
        );
        peer.join().expect("peer thread should observe TCP close");
    }

    #[test]
    fn selected_log_export_distinguishes_missing_and_empty_entries() {
        assert!(selected_logs_csv(None).is_none());
        assert_eq!(
            selected_logs_csv(Some(Vec::new())).unwrap(),
            "Timestamp,Direction,FrameType,Detail,RawBytes\n",
        );
    }

    #[test]
    fn create_request_deserializes_broadcast_address() {
        let json = r#"{
            "target_address": "127.0.0.1",
            "port": 2404,
            "common_addresses": [1],
            "broadcast_address": 65280
        }"#;
        let req: CreateConnectionRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.broadcast_address, Some(0xFF00));
    }

    #[test]
    fn create_request_missing_broadcast_address_is_none() {
        let json = r#"{"target_address":"127.0.0.1","port":2404,"common_addresses":[1]}"#;
        let req: CreateConnectionRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.broadcast_address, None);
    }

    #[test]
    fn tls_version_str_maps_all_variants() {
        assert_eq!(tls_version_str(TlsVersionPolicy::Auto), "auto");
        assert_eq!(tls_version_str(TlsVersionPolicy::Tls12Only), "tls12_only");
        assert_eq!(tls_version_str(TlsVersionPolicy::Tls13Only), "tls13_only");
    }

    // Regression: ConnectionInfo must echo the TLS file paths/policy so the
    // edit dialog reads them from the connection itself. Before this, the DTO
    // dropped them and cert-path edits silently reverted on reopen.
    #[test]
    fn connection_info_echoes_tls_paths() {
        let cfg = MasterConfig {
            target_address: "10.0.0.1".into(),
            port: 2404,
            tls: TlsConfig {
                enabled: true,
                ca_file: "/etc/ca.pem".into(),
                cert_file: "/etc/client.pem".into(),
                key_file: "/etc/client-key.pem".into(),
                accept_invalid_certs: true,
                version: TlsVersionPolicy::Tls13Only,
                ..Default::default()
            },
            ..MasterConfig::default()
        };
        let info = ConnectionInfo::from_config(
            "conn_1".into(),
            "Disconnected".into(),
            vec![1, 2],
            &cfg,
            Vec::new(),
        );
        assert!(info.use_tls);
        assert_eq!(info.ca_file, "/etc/ca.pem");
        assert_eq!(info.cert_file, "/etc/client.pem");
        assert_eq!(info.key_file, "/etc/client-key.pem");
        assert!(info.accept_invalid_certs);
        assert_eq!(info.tls_version, "tls13_only");
    }

    #[test]
    fn connection_info_echoes_socks5_settings() {
        let cfg = MasterConfig {
            socks5: Socks5Config {
                enabled: true,
                proxy_address: "proxy.example.com".into(),
                proxy_port: 1088,
                username: "operator".into(),
                password: "secret".into(),
                remote_dns: false,
            },
            ..MasterConfig::default()
        };
        let info = ConnectionInfo::from_config(
            "conn_1".into(),
            "Disconnected".into(),
            vec![1],
            &cfg,
            Vec::new(),
        );
        assert!(info.use_socks5);
        assert_eq!(info.socks5_proxy_address, "proxy.example.com");
        assert_eq!(info.socks5_proxy_port, 1088);
        assert_eq!(info.socks5_username, "operator");
        assert_eq!(info.socks5_password, "secret");
        assert!(!info.socks5_remote_dns);
    }

    #[test]
    fn resolve_mode_explicit_wins() {
        assert_eq!(resolve_control_mode(Some("select"), None), ControlMode::Select);
        assert_eq!(resolve_control_mode(Some("execute"), None), ControlMode::Execute);
        assert_eq!(resolve_control_mode(Some("sbo"), None), ControlMode::Sbo);
        // 显式 control_mode 覆盖旧 select 字段
        assert_eq!(resolve_control_mode(Some("execute"), Some(true)), ControlMode::Execute);
    }

    #[test]
    fn resolve_mode_legacy_fallback() {
        assert_eq!(resolve_control_mode(None, Some(true)), ControlMode::Sbo);
        assert_eq!(resolve_control_mode(None, Some(false)), ControlMode::Execute);
        assert_eq!(resolve_control_mode(None, None), ControlMode::Execute);
        // 未知字符串回退看 select
        assert_eq!(resolve_control_mode(Some("bogus"), Some(true)), ControlMode::Sbo);
    }

    #[test]
    fn control_fields_are_checked_before_narrowing() {
        let mut request: ControlCommandRequest = serde_json::from_value(serde_json::json!({
            "connection_id": "c1", "common_address": 65534, "ioa": 16777215,
            "command_type": "single", "value": "true", "qualifier": 31, "cot": 63
        })).unwrap();
        validate_control_request(&request).unwrap();
        for ioa in [16777216, 16777217, u32::MAX] {
            request.ioa = ioa;
            assert!(validate_control_request(&request).is_err());
        }
        request.ioa = 0;
        for ca in [0, 65535] {
            request.common_address = ca;
            assert!(validate_control_request(&request).is_err());
        }
        request.common_address = 1;
        request.cot = Some(64);
        assert!(validate_control_request(&request).is_err());
        request.cot = None;
        request.qualifier = Some(32);
        assert!(validate_control_request(&request).is_err());
        request.command_type = "setpoint_float".into();
        request.value = "50.025".into();
        request.qualifier = Some(128);
        assert!(validate_control_request(&request).is_err());
        request.qualifier = Some(127);
        validate_control_request(&request).unwrap();
        request.value = "1e100".into();
        assert!(validate_control_request(&request).is_err());
    }

    #[test]
    fn bitstring_rejects_wrapped_or_conflicting_values() {
        let mut request: ControlCommandRequest = serde_json::from_value(serde_json::json!({
            "connection_id": "c1", "common_address": 1, "ioa": 104,
            "command_type": "bitstring", "value": "0xFFFFFFFF", "bitstring": u32::MAX
        })).unwrap();
        assert_eq!(control_bitstring(&request).unwrap(), u32::MAX);
        for invalid in ["-1", "4294967296", "1.5", "1"] {
            request.value = invalid.into();
            assert!(control_bitstring(&request).is_err());
        }
        request.value.clear();
        assert_eq!(control_bitstring(&request).unwrap(), u32::MAX);
        request.bitstring = None;
        request.value = "0x00FF0000".into();
        assert_eq!(control_bitstring(&request).unwrap(), 16711680);
    }

    #[test]
    fn build_single_select_bit_set() {
        // value=true, select=true, qu=0 → SCO = 0x80 | 0x01 = 0x81
        let sel = build_control_frames_single(1, 1, true, true, 0, 6);
        assert_eq!(*sel.last().unwrap(), 0x81, "select 帧 SCO 应置 S/E 位(bit7)");
        // value=true, select=false → SCO = 0x01
        let exe = build_control_frames_single(1, 1, true, false, 0, 6);
        assert_eq!(*exe.last().unwrap(), 0x01, "execute 帧 SCO 不应置 S/E 位");
    }

    #[test]
    fn normalized_raw_string_recovers_wire_nva() {
        // 主站把线上 NVA 解码为 `nva as f32 / 32767.0`；显示必须无损还原成原始整数。
        for nva in [-32768i16, -32767, -16384, -1, 0, 1, 16384, 32766, 32767] {
            let decoded = nva as f32 / 32767.0;
            assert_eq!(super::normalized_raw_string(decoded), nva.to_string(), "nva={}", nva);
        }
    }
}
