export type DictShape = {
  common: {
    confirm: string
    cancel: string
    ok: string
    close: string
    save: string
    refresh: string
    clear: string
    export: string
    delete: string
    browse: string
    certificateFiles: string
    privateKeyFiles: string
  }
  toolbar: {
    menuConfig: string
    menuConnection: string
    menuCommands: string
    menuTools: string
    menuHelp: string

    newConnection: string
    connect: string
    disconnect: string
    editConnection: string
    delete: string
    sendGI: string
    deactivateGI: string
    clockSync: string
    counterRead: string
    deactivateCounterRead: string
    customControl: string
    parseFrame: string
    parseFrameInLog: string
    checkUpdate: string
    checkingUpdate: string
    alreadyLatest: string
    updateCheckFailed: string
    updateCheckFailedMirrorPrompt: string
    appTitle: string
    about: string
    saveConfig: string
    openConfig: string
    configSaved: string
    configLoaded: string
    configSaveFailed: string
    configLoadFailed: string
    broadcast: string
    broadcastGi: string
    broadcastCounterRead: string
    broadcastGiDeactivation: string
    broadcastCounterReadDeactivation: string
    broadcastAddressLabel: string
    giAllCAs: string
  }
  newConn: {
    title: string
    editTitle: string
    disconnectFirst: string
    disconnectToEditConfirm: string
    targetAddress: string
    port: string
    commonAddress: string
    commonAddressHint: string
    invalidCA: string
    enableSocks5: string
    socks5ProxyAddress: string
    socks5ProxyPort: string
    socks5Username: string
    socks5Password: string
    socks5CredentialsHint: string
    socks5RemoteDns: string
    socks5RemoteDnsHint: string
    socks5EndpointInvalid: string
    socks5CredentialsIncomplete: string
    socks5CredentialsTooLong: string
    enableTls: string
    tlsVersion: string
    tlsAuto: string
    tls12: string
    tls13: string
    tls13WinWarn: string
    caFile: string
    certFile: string
    keyFile: string
    acceptInvalidCerts: string
    create: string
    protocolParams: string
    protocolParamsHint: string
    unitSeconds: string
    channelRetry: string
    defaultQoi: string
    defaultQcc: string
    interrogatePeriod: string
    counterInterrogatePeriod: string
    timingCorrected: string
    broadcastAddress: string
    broadcastAddressHint: string
    broadcastAddressInvalid: string
  }
  tree: {
    title: string
    noConnections: string
    deleteConnection: string
    editConnection: string
    batchManage: string
    batchCancel: string
    selectAll: string
    deleteSelected: string
    batchDeleting: string
    confirmBatchDelete: string
    confirmDeleteConnection: string
    batchDeleteResult: string
    collapseAll: string
    expandAll: string
    collapseConnection: string
    expandConnection: string
  }
  category: {
    single_point: string
    double_point: string
    step_position: string
    bitstring: string
    normalized_measured: string
    scaled_measured: string
    float_measured: string
    integrated_totals: string
  }
  table: {
    allData: string
    countSuffix: string
    countOf: string
    chooseConnection: string
    chooseConnectionHint: string
    searchPlaceholder: string
    type: string
    value: string
    quality: string
    timestamp: string
    noData: string
    noDataHint: string
    setpoint: string
    copyIoa: string
    copyValue: string
    freeControl: string
    dpIntermediate: string
    dpIndeterminate: string
    selectFiltered: string
    invertFiltered: string
    clearSelection: string
    selectedCount: string
    enterMultiSelect: string
    exitMultiSelect: string
  }
  valuePanel: {
    title: string
    selectPointHint: string
    selectPointHintSub: string
    selectedPoint: string
    type: string
    category: string
    value: string
    quality: string
    qualityValid: string
    qualityInvalid: string
    timestamp: string
    timestampNone: string
    quickControl: string
    sendSetpoint: string
    sboLabel: string
    sboTwoStep: string
    sboDirect: string
    notControllable: string
    doubleIntermediate: string
    doubleInvalid: string
  }
  quality: {
    legendTitle: string
    bits: Record<'iv' | 'nt' | 'sb' | 'bl' | 'ov', { name: string; desc: string }>
  }
  doublePoint: {
    legendTitle: string
    tokens: Record<'intermediate' | 'off' | 'on' | 'indeterminate', string>
    states: Record<'intermediate' | 'off' | 'on' | 'indeterminate', string>
  }
  log: {
    title: string
    noConnections: string
    noLogs: string
    noMatches: string
    autoScroll: string
    allDirections: string
    allFrames: string
    iFrames: string
    sFrames: string
    uFrames: string
    searchPlaceholder: string
    filteredCount: string
    resizeColumn: string
    timeCol: string
    directionCol: string
    frameCol: string
    causeCol: string
    detailCol: string
    rawCol: string
    refresh: string
    clear: string
    export: string
    exporting: string
    exportFailed: string
    backendDetailFallback: string
    masterConnected: string
    singleCommand: string
    doubleCommand: string
    stepCommand: string
    setpointNormalized: string
    setpointScaled: string
    setpointFloat: string
    frame: {
      iFrame: string
      sFrame: string
      uFrame: string
      uStartAct: string
      uStartCon: string
      uStopAct: string
      uStopCon: string
      uTestAct: string
      uTestCon: string
      generalInterrogation: string
      counterRead: string
      counterInterrogation: string
      clockSync: string
      singleCommand: string
      doubleCommand: string
      stepCommand: string
      setpointNormalized: string
      setpointScaled: string
      setpointFloat: string
      bitstring: string
      rawApdu: string
      connectionEvent: string
    }
    cot: Record<string, string>
  }
  control: {
    title: string
    targetCa: string
    caCustom: string
    integerRange: string
    invalidFloat: string
    ioa: string
    commandType: string
    cmdSingle: string
    cmdDouble: string
    cmdStep: string
    cmdSetNorm: string
    cmdSetScaled: string
    cmdSetFloat: string
    cmdBitstring: string
    optOff: string
    optOn: string
    optIntermediate: string
    optOpen: string
    optClose: string
    optInvalid: string
    optStepDown: string
    optStepUp: string
    valueRangeScaled: string
    valueRangeNormalized: string
    valueLabel: string
    valueRangeBitstring: string
    bitstringHex: string
    sboLabel: string
    sboTwoStep: string
    sboDirect: string
    bitstringNoSbo: string
    advancedSummary: string
    qulqlLabel: string
    qulqlIgnored: string
    qulqlSingle: string
    qulqlSetpoint: string
    qulqlBitstring: string
    cotLabel: string
    controlMode: string
    modeExecute: string
    modeSelect: string
    modeSbo: string
    modeSelectHint: string
    cot6: string
    cot7: string
    cot8: string
    cot9: string
    cot10: string
    sending: string
    waitingForConfirmation: string
    selectConfirmed: string
    executeConfirmed: string
    deactivateConfirmed: string
    sentUnconfirmed: string
    resultUnconfirmed: string
    confirmationDuration: string
    sendDuration: string
    elapsedDuration: string
    send: string
  }
  about: {
    whatsNew: string
    homepage: string
    onlineDemoLabel: string
    homepageLabel: string
    releasesLabel: string
    copiedSuffix: string
  }
  appDialog: {
    cancel: string
    ok: string
    titleAlert: string
    titleConfirm: string
    titlePrompt: string
    backendMessageFallback: string
  }
  errors: {
    connectFailed: string
  }
  update: {
    available: string
    newVersion: string
    changelog: string
    ready: string
    installNow: string
    installNextLaunch: string
    skip: string
    working: string
    failedTitle: string
  }
  rawSend: {
    title: string
    hint: string
    hexLabel: string
    preview: string
    templatesLabel: string
    templateGeneralInterrogationAct: string
    invalidChars: string
    empty: string
    oddDigits: string
    invalidApdu: string
    frameI: string
    frameS: string
    frameU: string
    lengthSummary: string
    lengthOk: string
    lengthBad: string
    noConnection: string
    sent: string
    byteCount: string
    sending: string
    send: string
  }
  parseFrame: {
    title: string
    hint: string
    hexLabel: string
    templatesLabel: string
    errEmpty: string
    parse: string
    parsing: string
    apciI: string
    apciS: string
    apciU: string
    bytes: string
    startByte: string
    apduLength: string
    controlField: string
    seqNo: string
    typeRow: string
    cotNegative: string
    cotTest: string
    cotNames: Record<string, string>
    oa: string
    ca: string
    objects: string
    objectsCount: string
    colValue: string
    colQuality: string
    colTimestamp: string
    colRaw: string
    dpIntermediate: string
    dpIndeterminate: string
  }
  theme: { toLight: string; toDark: string }
  _test: { interp: string }
}

const dict: DictShape = {
  common: {
    confirm: '确认',
    cancel: '取消',
    ok: '确定',
    close: '关闭',
    save: '保存',
    refresh: '刷新',
    clear: '清空',
    export: '导出',
    delete: '删除',
    browse: '浏览…',
    certificateFiles: '证书文件',
    privateKeyFiles: '私钥文件',
  },
  toolbar: {
    menuConfig: '配置',
    menuConnection: '连接',
    menuCommands: '召唤',
    menuTools: '工具',
    menuHelp: '帮助',

    newConnection: '新建连接',
    connect: '连接',
    disconnect: '断开',
    editConnection: '编辑连接',
    delete: '删除',
    sendGI: '总召唤',
    deactivateGI: '停止总召',
    clockSync: '时钟同步',
    counterRead: '累计量召唤',
    deactivateCounterRead: '停止计量召唤',
    customControl: '自定义控制',
    parseFrame: '报文解析',
    parseFrameInLog: '解析此报文',
    checkUpdate: '检查更新',
    checkingUpdate: '检查中…',
    alreadyLatest: '已是最新版本',
    updateCheckFailed: '更新检查失败',
    updateCheckFailedMirrorPrompt: '更新检查失败,可能无法访问 GitHub。是否打开国内镜像下载页面?',
    appTitle: 'IEC104 Master',
    about: '关于',
    saveConfig: '保存配置',
    openConfig: '打开配置',
    configSaved: '配置已保存',
    configLoaded: '已加载 {count} 个连接',
    configSaveFailed: '保存失败',
    configLoadFailed: '打开失败',
    broadcast: '广播',
    broadcastGi: '广播总召',
    broadcastCounterRead: '广播计量召唤',
    broadcastGiDeactivation: '广播停止总召',
    broadcastCounterReadDeactivation: '广播停止计量召唤',
    broadcastAddressLabel: '当前广播地址',
    giAllCAs: '全部 CA',
  },
  newConn: {
    title: '新建连接',
    editTitle: '编辑连接',
    disconnectFirst: '请先断开此连接再编辑',
    disconnectToEditConfirm: '编辑连接会先断开当前连接，是否继续？',
    targetAddress: '目标地址',
    port: '端口',
    commonAddress: '公共地址 (CA)',
    commonAddressHint: '多个公共地址用逗号分隔，例如 1, 2, 3',
    invalidCA: '请填写公共地址，每项必须是 1 到 65534 的十进制整数',
    enableSocks5: '通过 SOCKS5 代理连接',
    socks5ProxyAddress: 'SOCKS5 代理地址',
    socks5ProxyPort: 'SOCKS5 代理端口',
    socks5Username: '用户名（可选）',
    socks5Password: '密码（可选）',
    socks5CredentialsHint: '用户名和密码必须同时填写；密码不会写入界面缓存，但保存连接配置文件时会随配置写入',
    socks5RemoteDns: '由代理远程解析目标域名',
    socks5RemoteDnsHint: '启用后域名原样发送给代理，可避免本地 DNS 查询；IP 地址不受影响',
    socks5EndpointInvalid: '请填写有效的 SOCKS5 代理地址和端口 (1–65535)',
    socks5CredentialsIncomplete: 'SOCKS5 用户名和密码必须同时填写或同时留空',
    socks5CredentialsTooLong: 'SOCKS5 用户名和密码均不能超过 255 个 UTF-8 字节',
    enableTls: '启用 TLS',
    tlsVersion: 'TLS 版本',
    tlsAuto: '自动',
    tls12: '仅 TLS 1.2',
    tls13: '仅 TLS 1.3',
    tls13WinWarn: '当前 Windows 的 SChannel 可能不支持 TLS 1.3(Windows 10/Server 2019 及更早均不支持,需 Windows 11/Server 2022+)。若握手失败,请改用「自动」或「仅 TLS 1.2」。',
    caFile: 'CA 证书路径',
    certFile: '客户端证书路径',
    keyFile: '客户端密钥路径',
    acceptInvalidCerts: '接受无效证书（测试用）',
    create: '创建',
    protocolParams: 'IEC 104 协议参数',
    protocolParamsHint: 'T0 是单次连接建立超时；Channel Retry 是失败后再次尝试前的固定等待（0 表示立即重试，无次数上限或退避）。t1/t2/t3/k/w 遵循 IEC 60870-5-104 §5.2；召唤周期为 0 时禁用自动召唤。',
    unitSeconds: '秒',
    channelRetry: 'Channel Retry（重试间隔）',
    defaultQoi: '默认 QOI（总召唤限定词）',
    defaultQcc: '默认 QCC（计数量召唤限定词）',
    interrogatePeriod: '总召唤周期 (秒，0=关闭)',
    counterInterrogatePeriod: '计数量召唤周期 (秒，0=关闭)',
    timingCorrected: '已自动调整以满足约束 (t2<t1<t3, w≤⌊2k/3⌋): {detail}',
    broadcastAddress: '广播公共地址',
    broadcastAddressHint: '4 位十六进制，默认 FFFF；常见方言 FF00',
    broadcastAddressInvalid: '请输入 1-4 位十六进制',
  },
  tree: {
    title: '连接列表',
    noConnections: '暂无连接',
    deleteConnection: '删除连接',
    editConnection: '编辑连接',
    batchManage: '批量管理',
    batchCancel: '完成',
    selectAll: '全选',
    deleteSelected: '删除已选 ({n})',
    batchDeleting: '删除中 {completed}/{total}',
    confirmBatchDelete: '确定删除选中的 {n} 个连接？已连接的会断开，接收数据和通信日志将被清除。此操作无法撤销。',
    confirmDeleteConnection: '确定删除连接 {connection}？已连接的会断开，接收数据和通信日志将被清除。此操作无法撤销。',
    batchDeleteResult: '已删除 {deleted} 个连接，失败 {failed} 个。',
    collapseAll: '全部收起',
    expandAll: '全部展开',
    collapseConnection: '收起连接 {connection}',
    expandConnection: '展开连接 {connection}',
  },
  category: {
    single_point: '单点 (SP)',
    double_point: '双点 (DP)',
    step_position: '步位置 (ST)',
    bitstring: '位串 (BO)',
    normalized_measured: '归一化 (ME_NA)',
    scaled_measured: '标度化 (ME_NB)',
    float_measured: '浮点 (ME_NC)',
    integrated_totals: '累计量 (IT)',
  },
  table: {
    allData: '全部数据',
    countSuffix: '个数据点',
    countOf: '/',
    chooseConnection: '选择一个连接查看数据',
    chooseConnectionHint: '在左侧连接树中点击一个连接查看接收数据',
    searchPlaceholder: '搜索 IOA / 类型...',
    type: '类型',
    value: '值',
    quality: '品质',
    timestamp: '时间戳',
    noData: '暂无接收数据',
    noDataHint: '连接后发送总召唤，或等待自发上送数据',
    setpoint: '设定值...',
    copyIoa: '复制 IOA',
    copyValue: '复制值',
    freeControl: '自由控制...',
    dpIntermediate: '中间',
    dpIndeterminate: '不确定',
    selectFiltered: '全选当前筛选',
    invertFiltered: '反选当前筛选',
    clearSelection: '清空选择',
    selectedCount: '已选 {count}',
    enterMultiSelect: '多选',
    exitMultiSelect: '退出多选',
  },
  valuePanel: {
    title: '数据点详情',
    selectPointHint: '未选择数据点',
    selectPointHintSub: '在数据点表中点击任意一行查看详情',
    selectedPoint: '选中数据点',
    type: '类型',
    category: '分类',
    value: '值',
    quality: '品质',
    qualityValid: 'OK (有效)',
    qualityInvalid: 'IV (无效)',
    timestamp: '时间戳',
    timestampNone: '无',
    quickControl: '快捷控制',
    sendSetpoint: '发送设定值',
    sboLabel: '选择-执行 (SbO)',
    sboTwoStep: '自动两步',
    sboDirect: '直接执行',
    notControllable: '此类型不支持控制操作',
    doubleIntermediate: '中间',
    doubleInvalid: '不确定',
  },
  quality: {
    legendTitle: '品质描述词 QDS · IEC 60870-5-101',
    bits: {
      iv: { name: '无效', desc: '值不可信 —— 采集/传感器故障' },
      nt: { name: '非现时', desc: '陈旧值 —— 数据源已失联' },
      sb: { name: '被取代', desc: '人工置数 —— 非现场采集' },
      bl: { name: '被闭锁', desc: '已闭锁 —— 停止刷新' },
      ov: { name: '溢出', desc: '超出量程 —— 仅测量类' },
    },
  },
  doublePoint: {
    legendTitle: '双点遥信 DPI · 双位置状态',
    tokens: {
      intermediate: '中间',
      off: 'OFF',
      on: 'ON',
      indeterminate: '不确定',
    },
    states: {
      intermediate: 'DPI=0 中间态 · 双位均为 0(动作过程 / 未定义)',
      off: 'DPI=1 分闸(断开)',
      on: 'DPI=2 合闸(闭合)',
      indeterminate: 'DPI=3 不确定态 · 双位均为 1(故障 / 矛盾指示)',
    },
  },
  log: {
    title: '通信日志',
    noConnections: '暂无连接',
    noLogs: '暂无日志',
    noMatches: '没有符合当前筛选条件的日志',
    autoScroll: '自动滚动',
    allDirections: '全部方向',
    allFrames: '全部帧',
    iFrames: 'I 帧',
    sFrames: 'S 帧',
    uFrames: 'U 帧',
    searchPlaceholder: '搜索时间、方向、帧、传送原因、详情或原始报文',
    filteredCount: '{visible} / {total}',
    resizeColumn: '调整“{column}”列宽',
    timeCol: '时间',
    directionCol: '方向',
    frameCol: '帧类型',
    causeCol: '传送原因',
    detailCol: '详情',
    rawCol: '原始数据',
    refresh: '刷新',
    clear: '清空',
    export: '导出 CSV',
    exporting: '导出中…',
    exportFailed: '导出 CSV 失败',
    backendDetailFallback: '后端事件（技术上下文：{technical}）',
    masterConnected: '已连接到 {address}（{transport}）',
    singleCommand: '单点命令 IOA={ioa} val={val}',
    doubleCommand: '双点命令 IOA={ioa} val={val}',
    stepCommand: '步调节命令 IOA={ioa} val={val}',
    setpointNormalized: '归一化设定值 IOA={ioa} val={val}',
    setpointScaled: '标度化设定值 IOA={ioa} val={val}',
    setpointFloat: '浮点设定值 IOA={ioa} val={val}',
    frame: {
      iFrame: 'I {value}',
      sFrame: 'S 帧',
      uFrame: 'U 帧',
      uStartAct: 'U 启动激活',
      uStartCon: 'U 启动确认',
      uStopAct: 'U 停止激活',
      uStopCon: 'U 停止确认',
      uTestAct: 'U 测试激活',
      uTestCon: 'U 测试确认',
      generalInterrogation: '总召',
      counterRead: '计数召唤',
      counterInterrogation: '累计量召唤',
      clockSync: '对时',
      singleCommand: '单点命令',
      doubleCommand: '双点命令',
      stepCommand: '步调节命令',
      setpointNormalized: '归一设定值',
      setpointScaled: '标度设定值',
      setpointFloat: '浮点设定值',
      bitstring: '位串命令',
      rawApdu: '原始 APDU',
      connectionEvent: '连接事件',
    },
    cot: {
      unknown: '未知({cot})',
      '1': '周期/循环',
      '2': '背景扫描',
      '3': '突发',
      '4': '初始化',
      '5': '请求',
      '6': '激活',
      '7': '激活确认',
      '8': '停止激活',
      '9': '停止激活确认',
      '10': '激活终止',
      '11': '远方命令引起的返回信息',
      '12': '本地命令引起的返回信息',
      '13': '文件传输',
      '20': '响应总召',
      '21': '响应第1组召唤',
      '22': '响应第2组召唤',
      '23': '响应第3组召唤',
      '24': '响应第4组召唤',
      '25': '响应第5组召唤',
      '26': '响应第6组召唤',
      '27': '响应第7组召唤',
      '28': '响应第8组召唤',
      '29': '响应第9组召唤',
      '30': '响应第10组召唤',
      '31': '响应第11组召唤',
      '32': '响应第12组召唤',
      '33': '响应第13组召唤',
      '34': '响应第14组召唤',
      '35': '响应第15组召唤',
      '36': '响应第16组召唤',
      '37': '响应计数器总召',
      '38': '响应第1组计数器召唤',
      '39': '响应第2组计数器召唤',
      '40': '响应第3组计数器召唤',
      '41': '响应第4组计数器召唤',
      '44': '未知类型标识',
      '45': '未知传送原因',
      '46': '未知公共地址',
      '47': '未知信息对象地址',
    },
  },
  control: {
    title: '发送控制命令',
    targetCa: '目标公共地址 (CA)',
    caCustom: '其他 (手动输入)',
    integerRange: '{field} 必须是 {min} 到 {max} 的整数',
    invalidFloat: '请输入有效的 32 位浮点数',
    ioa: 'IOA (信息对象地址)',
    commandType: '命令类型',
    cmdSingle: '单点命令 (C_SC_NA_1 · 45)',
    cmdDouble: '双点命令 (C_DC_NA_1 · 46)',
    cmdStep: '步调节命令 (C_RC_NA_1 · 47)',
    cmdSetNorm: '归一化设定值 (C_SE_NA_1 · 48)',
    cmdSetScaled: '标度化设定值 (C_SE_NB_1 · 49)',
    cmdSetFloat: '浮点设定值 (C_SE_NC_1 · 50)',
    cmdBitstring: '位串命令 (C_BO_NA_1 · 51)',
    optOff: '分闸 OFF',
    optOn: '合闸 ON',
    optIntermediate: '中间',
    optOpen: '分',
    optClose: '合',
    optInvalid: '不确定',
    optStepDown: '降',
    optStepUp: '升',
    valueRangeScaled: '值 (-32768 ~ 32767)',
    valueRangeNormalized: '归一化值 (原始整数 -32768 ~ 32767)',
    valueLabel: '值',
    valueRangeBitstring: '值 (32 位无符号)',
    bitstringHex: '十六进制',
    sboLabel: '选择-执行 (SbO)',
    sboTwoStep: '自动两步',
    sboDirect: '直接执行',
    bitstringNoSbo: '位串命令不支持 SbO',
    advancedSummary: '高级参数 (QU/QL/COT)',
    qulqlLabel: 'QU/QL 限定词',
    qulqlIgnored: 'QU/QL (忽略)',
    qulqlSingle: 'QU: 0=无附加定义, 1=短脉冲, 2=长脉冲, 3=持续 (写入命令字节 bit2..6)',
    qulqlSetpoint: 'QL: 0..127 (写入 QOS 低 7 位)',
    qulqlBitstring: '位串命令无 QU/QL,本字段忽略',
    cotLabel: 'COT 传送原因',
    controlMode: '控制模式',
    modeExecute: '仅执行 (Execute)',
    modeSelect: '仅选择 (Select)',
    modeSbo: '自动两步 (SBO)',
    modeSelectHint: '仅发一条选择帧 (S/E=1),不自动跟发执行帧',
    cot6: '6 - 激活',
    cot7: '7 - 激活确认',
    cot8: '8 - 停止激活',
    cot9: '9 - 停止激活确认',
    cot10: '10 - 激活终止',
    sending: '发送中...',
    waitingForConfirmation: '等待确认…',
    selectConfirmed: '选择已确认',
    executeConfirmed: '执行已确认',
    deactivateConfirmed: '停止激活已确认',
    sentUnconfirmed: '已发送，未等待确认',
    resultUnconfirmed: '尚未核实确认结果',
    confirmationDuration: '确认耗时 {ms} 毫秒',
    sendDuration: '发送耗时 {ms} 毫秒',
    elapsedDuration: '耗时 {ms} 毫秒',
    send: '发送',
  },
  about: {
    whatsNew: '本次更新',
    homepage: '项目主页',
    onlineDemoLabel: '在线体验 SimLab',
    homepageLabel: '项目主页',
    releasesLabel: '历史版本',
    copiedSuffix: '已复制到剪贴板',
  },
  appDialog: {
    cancel: '取消',
    ok: '确定',
    titleAlert: '提示',
    titleConfirm: '确认',
    titlePrompt: '输入',
    backendMessageFallback: '后端操作失败（技术上下文：{technical}）',
  },
  errors: {
    connectFailed: '连接失败: {err}\n将每 {sec} 秒自动重试,点击「断开」可停止。',
  },
  update: {
    available: '检测到新版本',
    newVersion: '新版本 v{version} 可用',
    changelog: '更新说明',
    ready: '更新已在后台下载完成，可以安装。',
    installNow: '立即更新',
    installNextLaunch: '下次启动自动更新',
    skip: '跳过此版本',
    working: '正在处理…',
    failedTitle: '更新失败',
  },
  rawSend: {
    title: '原始报文发送',
    hint: '发送任意 APDU。I 帧的 SSN/RSN 与 S 帧的 RSN 会被自动覆写为当前会话计数；U 帧 (STARTDT/STOPDT/TESTFR) 原样透传。',
    hexLabel: '十六进制字节（允许空格、换行或逗号）',
    preview: '解析预览',
    templatesLabel: '模板：',
    templateGeneralInterrogationAct: '总召唤 act',
    invalidChars: '包含非法字符',
    empty: '为空',
    oddDigits: '共 {n} 个十六进制数字，需要偶数个',
    invalidApdu: '{bytes} 字节，首字节 0x{firstByte}（合规 APDU 需至少 6 字节且首字节为 0x68）',
    frameI: 'I 帧',
    frameS: 'S 帧',
    frameU: 'U 帧',
    lengthSummary: '{frameType}，LEN={declared}（期望总长 {expected}/实际 {actual}）{status}',
    lengthOk: '校验通过',
    lengthBad: '长度不符',
    noConnection: '未选择连接',
    sent: '已发送：',
    byteCount: '{n} 字节 @ {timestamp}',
    sending: '发送中…',
    send: '发送',
  },
  parseFrame: {
    title: '报文解析器',
    hint: '粘贴一段 IEC 60870-5-104 APDU 的十六进制字节,自动展开 APCI/ASDU/IOA 详情。支持空格、换行、逗号分隔。',
    hexLabel: '十六进制字节',
    templatesLabel: '模板:',
    errEmpty: '请输入 hex 报文',
    parse: '解析 (Ctrl+Enter)',
    parsing: '解析中...',
    apciI: 'I 帧 (Information)',
    apciS: 'S 帧 (Supervisory)',
    apciU: 'U 帧 · {name}',
    bytes: '{n} 字节',
    startByte: '起始字节',
    apduLength: 'APDU 长度',
    controlField: '控制字段',
    seqNo: '序列号',
    typeRow: '类型',
    cotNegative: 'P/N=否定',
    cotTest: 'T=测试',
    cotNames: {
      '1': '周期', '2': '背景扫描', '3': '自发', '4': '初始化',
      '5': '请求', '6': '激活', '7': '激活确认', '8': '停止激活',
      '9': '停止确认', '10': '激活终止', '20': '总召唤响应', '37': '计数量召唤响应',
    },
    oa: 'OA (源地址)',
    ca: 'CA (公共地址)',
    objects: '信息对象',
    objectsCount: '{n} 个',
    colValue: '值',
    colQuality: '品质',
    colTimestamp: '时间戳',
    colRaw: '原始字节',
    dpIntermediate: '中间',
    dpIndeterminate: '不确定',
  },
  theme: {
    toLight: '切换到亮色主题',
    toDark: '切换到暗色主题',
  },
  _test: {
    interp: '订单 #{id} 由 {user} 创建',
  },
}

export default dict
