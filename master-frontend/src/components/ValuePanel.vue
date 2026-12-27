<script setup lang="ts">
import { inject, computed, ref, watch, onBeforeUnmount, type Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { ReceivedDataPointInfo, ControlResult } from '../types'
import { getControlConfig, asduHasTimestamp } from '../types'
import QualityIndicator from '@shared/components/QualityIndicator.vue'
import AppCheckbox from '@shared/components/ui/AppCheckbox.vue'
import { useI18n, localizeCategoryLabel } from '@shared/i18n'
import { formatDataPointValue, normalizeDoublePointCode } from '@shared/utils/dataPointValue'
import { formatAsduTypeWithId } from '@shared/utils/asduType'
import EmptyState from '@shared/components/EmptyState.vue'
import { controlResultStatus } from '../utils/controlResult'
import { controlValidationError } from '../utils/controlValidation'

const { t } = useI18n()
const selectedConnectionId = inject<Ref<string | null>>('selectedConnectionId')!
const selectedPoints = inject<Ref<ReceivedDataPointInfo[]>>('selectedPoints')!

const hasSelection = computed(() => selectedPoints.value.length > 0)
const firstPoint = computed(() => selectedPoints.value[0] ?? null)

// Control state
const cmdSelect = ref(false)
const setpointDraft = ref<string | number | null>(null)
const sending = ref(false)
const lastResult = ref<{ success: boolean; result?: ControlResult; error?: string } | null>(null)
const resultStatus = computed(() => lastResult.value?.result ? controlResultStatus(lastResult.value.result) : null)
let requestGeneration = 0

function resetRequest() {
  requestGeneration++
  sending.value = false
  lastResult.value = null
  setpointDraft.value = null
}

// Compare individual identity fields so a live value update keeps the draft
// and any pending command or confirmation for the same point.
watch([
  selectedConnectionId,
  () => firstPoint.value?.common_address,
  () => firstPoint.value?.ioa,
  () => firstPoint.value?.asdu_type,
], resetRequest, { flush: 'sync' })
onBeforeUnmount(resetRequest)

watch([setpointDraft, cmdSelect], () => { lastResult.value = null }, { flush: 'sync' })

// Auto-detect control config from selected point's category
const controlConfig = computed(() => {
  if (!firstPoint.value) return null
  return getControlConfig(firstPoint.value.category)
})

// Get current value string for highlighting active state
const currentValue = computed(() => firstPoint.value?.value ?? '')
const isBitstring = computed(() => controlConfig.value?.commandType === 'bitstring')
const setpointValue = computed({
  get() {
    if (setpointDraft.value !== null) return setpointDraft.value
    // Bitstrings are displayed as 0xXXXXXXXX. parseFloat would silently return 0.
    const value = Number(currentValue.value)
    return currentValue.value.trim() && Number.isFinite(value) ? String(value) : ''
  },
  set(value: string | number) { setpointDraft.value = value },
})

async function sendCommand(value: string | number | boolean) {
  if (!selectedConnectionId.value || !firstPoint.value || !controlConfig.value || sending.value) return
  const request = {
    connection_id: selectedConnectionId.value,
    ioa: firstPoint.value.ioa,
    common_address: firstPoint.value.common_address,
    command_type: controlConfig.value.commandType,
    value: String(value),
    select: !isBitstring.value && cmdSelect.value,
  }
  const error = controlValidationError(request)
  if (error) {
    lastResult.value = { success: false, error }
    return
  }
  const generation = ++requestGeneration
  sending.value = true
  lastResult.value = null

  try {
    const result = await invoke<ControlResult>('send_control_command', { request })
    if (generation === requestGeneration) lastResult.value = { success: true, result }
  } catch (e) {
    if (generation === requestGeneration) lastResult.value = { success: false, error: String(e) }
  } finally {
    if (generation === requestGeneration) sending.value = false
  }
}

function sendSetpoint() {
  sendCommand(setpointValue.value)
}

// Determine if an option matches the current value
function isActiveOption(optionValue: string): boolean {
  const cv = currentValue.value.toLowerCase()
  // single point
  if (optionValue === 'true') return cv === 'on'
  if (optionValue === 'false') return cv === 'off'
  // double point
  const point = firstPoint.value
  const isDoublePoint = point?.category === 'double_point'
    || point?.asdu_type.startsWith('M_DP_')
    || point?.asdu_type.startsWith('C_DC_')
  if (isDoublePoint && (optionValue === '0' || optionValue === '1' || optionValue === '2' || optionValue === '3')) {
    return normalizeDoublePointCode(cv) === optionValue
  }
  return false
}

</script>

<template>
  <div class="value-panel">
    <div class="panel-header">{{ t('valuePanel.title') }}</div>

    <EmptyState
      v-if="!hasSelection"
      compact
      :title="t('valuePanel.selectPointHint')"
      :hint="t('valuePanel.selectPointHintSub')"
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
        <rect x="4" y="3" width="16" height="18" rx="2" />
        <path d="M8 8h8M8 12h8M8 16h5" />
      </svg>
    </EmptyState>

    <template v-else>
      <!-- Selected point details -->
      <div class="detail-section">
        <div class="section-title">{{ t('valuePanel.selectedPoint') }}</div>
        <div v-for="point in selectedPoints" :key="`${point.common_address}|${point.ioa}|${point.asdu_type}`" class="detail-item">
          <div class="detail-row">
            <span class="detail-label">CA {{ point.common_address }} · IOA</span>
            <span class="detail-value mono">{{ point.ioa }}</span>
          </div>
          <div class="detail-row">
            <span class="detail-label">{{ t('valuePanel.type') }}</span>
            <span class="detail-value mono">{{ formatAsduTypeWithId(point.asdu_type, point.asdu_type_id) }}</span>
          </div>
          <div class="detail-row">
            <span class="detail-label">{{ t('valuePanel.category') }}</span>
            <span class="detail-value">{{ localizeCategoryLabel(point.category) }}</span>
          </div>
          <div class="detail-row">
            <span class="detail-label">{{ t('valuePanel.value') }}</span>
            <span class="detail-value mono">{{ formatDataPointValue(point, t) }}</span>
          </div>
          <div class="detail-row">
            <span class="detail-label">{{ t('valuePanel.quality') }}</span>
            <span class="detail-value">
              <QualityIndicator
                :quality="{ ov: point.quality_ov, bl: point.quality_bl, sb: point.quality_sb, nt: point.quality_nt, iv: point.quality_iv }"
                :show-ov="point.asdu_type.startsWith('M_ME')"
              />
            </span>
          </div>
          <div class="detail-row">
            <span class="detail-label">{{ t('valuePanel.timestamp') }}</span>
            <span class="detail-value mono">{{ asduHasTimestamp(point.asdu_type) ? (point.timestamp ?? t('valuePanel.timestampNone')) : t('valuePanel.timestampNone') }}</span>
          </div>
          <div v-if="selectedPoints.length > 1" class="detail-divider"></div>
        </div>
      </div>

      <!-- Smart control section -->
      <div v-if="controlConfig" class="control-section">
        <div class="section-title">{{ t('valuePanel.quickControl') }} - {{ controlConfig.label }}</div>

        <div class="control-form">
          <!-- Toggle (single point) -->
          <div v-if="controlConfig.widget === 'toggle'" class="toggle-buttons">
            <button
              v-for="opt in controlConfig.options"
              :key="opt.value"
              :class="['ctrl-btn', { active: isActiveOption(opt.value) }]"
              :disabled="sending || !selectedConnectionId"
              @click="sendCommand(opt.value)"
            >
              {{ opt.label }}
            </button>
          </div>

          <!-- Button group (double point) -->
          <div v-else-if="controlConfig.widget === 'button_group'" class="button-group">
            <button
              v-for="opt in controlConfig.options"
              :key="opt.value"
              :class="['ctrl-btn', 'ctrl-btn-sm', { active: isActiveOption(opt.value) }]"
              :disabled="sending || !selectedConnectionId"
              @click="sendCommand(opt.value)"
            >
              {{ opt.label }}
            </button>
          </div>

          <!-- Step buttons -->
          <div v-else-if="controlConfig.widget === 'step_buttons'" class="step-buttons">
            <button
              v-for="opt in controlConfig.options"
              :key="opt.value"
              class="ctrl-btn"
              :disabled="sending || !selectedConnectionId"
              @click="sendCommand(opt.value)"
            >
              {{ opt.value === '1' ? '&#9660;' : '&#9650;' }} {{ opt.label }}
            </button>
          </div>

          <!-- Slider (normalized) -->
          <div v-else-if="controlConfig.widget === 'slider'" class="slider-control">
            <div class="slider-row">
              <input
                type="range"
                class="slider-input"
                :disabled="sending"
                :min="controlConfig.min"
                :max="controlConfig.max"
                :step="controlConfig.step"
                v-model="setpointValue"
              />
              <input
                type="number"
                class="number-sm"
                :disabled="sending"
                :min="controlConfig.min"
                :max="controlConfig.max"
                :step="controlConfig.step"
                v-model="setpointValue"
              />
            </div>
            <button
              class="ctrl-btn ctrl-btn-primary"
              :disabled="sending || !selectedConnectionId"
              @click="sendSetpoint"
            >
              {{ t('valuePanel.sendSetpoint') }}
            </button>
          </div>

          <!-- Number input (scaled / float) -->
          <div v-else-if="controlConfig.widget === 'number_input'" class="number-control">
            <input
              type="number"
              class="form-input"
              :disabled="sending"
              :min="controlConfig.min"
              :max="controlConfig.max"
              :step="controlConfig.commandType === 'setpoint_float' ? 'any' : controlConfig.step"
              v-model="setpointValue"
              @keydown.enter="sendSetpoint"
            />
            <button
              class="ctrl-btn ctrl-btn-primary"
              :disabled="sending || !selectedConnectionId"
              @click="sendSetpoint"
            >
              {{ t('valuePanel.sendSetpoint') }}
            </button>
          </div>

          <!-- Select/Execute mode -->
          <div v-if="!isBitstring" class="toggle-row">
            <AppCheckbox v-model="cmdSelect" :disabled="sending" :label="t('valuePanel.sboLabel')" />
            <span class="toggle-hint">{{ cmdSelect ? t('valuePanel.sboTwoStep') : t('valuePanel.sboDirect') }}</span>
          </div>

          <!-- Control result indicator -->
          <div v-if="sending" class="result-indicator result-unconfirmed" role="status">{{ t('control.waitingForConfirmation') }}</div>
          <div v-if="lastResult" :class="['result-indicator', lastResult.success ? (resultStatus?.confirmed ? 'result-ok' : 'result-unconfirmed') : 'result-err']" role="status">
            <template v-if="lastResult.success && lastResult.result && resultStatus">
              <div class="result-steps">
                <span
                  v-for="(step, i) in lastResult.result.steps"
                  :key="i"
                  class="step-dot"
                  :title="step.action + ' ' + step.timestamp"
                >&#9679;</span>
              </div>
              <span class="result-text">{{ t(resultStatus.label) }} · {{ t(resultStatus.duration, { ms: lastResult.result.duration_ms }) }}</span>
            </template>
            <template v-else>
              <span class="result-text">{{ lastResult.error }}</span>
            </template>
          </div>
        </div>
      </div>

      <div v-else-if="firstPoint" class="no-control-hint">
        {{ t('valuePanel.notControllable') }}
      </div>
    </template>
  </div>
</template>

<style scoped>
.value-panel {
  padding: 0;
  font-size: 13px;
}

.panel-header {
  padding: 8px 12px;
  font-size: 11px;
  text-transform: uppercase;
  color: var(--text-muted);
  letter-spacing: 0.5px;
}

.detail-section {
  border-bottom: 1px solid var(--border-subtle);
  padding-bottom: 8px;
}

.section-title {
  padding: 6px 12px;
  font-size: 11px;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.3px;
}

.detail-item {
  padding: 0 4px;
}

.detail-row {
  display: flex;
  justify-content: space-between;
  padding: 3px 12px;
}

.detail-label {
  color: var(--text-muted);
  font-size: 12px;
}

.detail-value {
  color: var(--text-primary);
  font-size: 12px;
  text-align: right;
}

.detail-value.mono {
  font-family: var(--font-mono);
}

.detail-divider {
  height: 1px;
  background: var(--border-subtle);
  margin: 6px 12px;
}

.control-section {
  padding-bottom: 12px;
}

.control-form {
  padding: 0 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.toggle-buttons,
.button-group,
.step-buttons {
  display: flex;
  gap: 6px;
}

.button-group {
  flex-wrap: wrap;
}

.ctrl-btn {
  flex: 1;
  padding: 8px 12px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-md);
  background: var(--bg-raised);
  color: var(--text-primary);
  font-size: 12px;
  cursor: pointer;
  transition: background var(--duration-fast) var(--ease-out),
    border-color var(--duration-fast) var(--ease-out);
}

.ctrl-btn:hover:not(:disabled) {
  background: var(--bg-active);
}

.ctrl-btn:disabled {
  opacity: 0.4;
  cursor: default;
}

.ctrl-btn.active {
  background: var(--accent);
  color: var(--on-accent);
  border-color: var(--accent);
  font-weight: 600;
}

.ctrl-btn-sm {
  padding: 6px 8px;
  font-size: 11px;
}

.ctrl-btn-primary {
  background: var(--accent);
  color: var(--on-accent);
  border-color: var(--accent);
  font-weight: 600;
}

.ctrl-btn-primary:hover:not(:disabled) {
  background: var(--accent-hover);
  border-color: var(--accent-hover);
}

.slider-control {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.slider-row {
  display: flex;
  gap: 8px;
  align-items: center;
}

.slider-input {
  flex: 1;
  accent-color: var(--accent);
}

.number-sm {
  width: 72px;
  padding: 4px 6px;
  background: var(--bg-panel);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  color: var(--text-primary);
  font-size: 12px;
  font-family: var(--font-mono);
}

.number-sm:focus {
  outline: none;
  border-color: var(--accent);
}

.number-control {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.form-input {
  padding: 5px 8px;
  background: var(--bg-panel);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  color: var(--text-primary);
  font-size: 12px;
}

.form-input:focus {
  outline: none;
  border-color: var(--accent);
}

.toggle-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 2px 0;
}

.toggle-hint {
  font-size: 10px;
  color: var(--text-muted);
}

.result-indicator {
  padding: 6px 8px;
  border-radius: var(--radius-sm);
  font-size: 11px;
  display: flex;
  align-items: center;
  gap: 8px;
}

.result-ok {
  background: color-mix(in srgb, var(--success) 15%, transparent);
  border: 1px solid color-mix(in srgb, var(--success) 30%, transparent);
  color: var(--success);
}

.result-unconfirmed {
  background: var(--bg-panel);
  border: 1px solid var(--border-subtle);
  color: var(--text-muted);
}

.result-err {
  background: color-mix(in srgb, var(--danger) 15%, transparent);
  border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
  color: var(--danger);
}

.result-steps {
  display: flex;
  gap: 4px;
  font-size: 8px;
}

.step-dot {
  color: currentColor;
}

.result-text {
  font-family: var(--font-mono);
}

.no-control-hint {
  padding: 16px 12px;
  color: var(--text-muted);
  text-align: center;
  font-size: 12px;
  font-style: italic;
}
</style>
