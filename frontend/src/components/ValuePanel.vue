<script setup lang="ts">
import { inject, computed, ref, watch, onBeforeUnmount, type Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { dialogKey } from '@shared/composables/useDialog'
import type { showAlert as ShowAlert } from '@shared/composables/useDialog'
import type { DataPointInfo } from '../types'
import { formatDataPointValue } from '@shared/utils/dataPointValue'
import { useI18n, localizeCategoryLabel } from '@shared/i18n'
import EmptyState from '@shared/components/EmptyState.vue'
import QualityIndicator, { type QualityBits } from '@shared/components/QualityIndicator.vue'
import { formatAsduTypeWithId } from '../constants/asduTypes'

const { t } = useI18n()
const { showAlert } = inject<{ showAlert: typeof ShowAlert }>(dialogKey)!
const selectedServerId = inject<Ref<string | null>>('selectedServerId')!
const selectedCA = inject<Ref<number | null>>('selectedCA')!
const selectedPoints = inject<Ref<DataPointInfo[]>>('selectedPoints')!

const hasSelection = computed(() => selectedPoints.value.length > 0)
const isSingle = computed(() => selectedPoints.value.length === 1)
// 表格与单点查询均使用后端 data_point_to_info。详情直接使用同一份快照，
// 避免快速切点时旧 IPC 响应覆盖新选区。写入时只覆盖对应字段，下一次轮询接管。
const localValue = ref<string | null>(null)
const localQuality = ref<QualityBits | null>(null)
const savingValue = ref(false)
const savingQuality = ref(false)
let selectionVersion = 0
onBeforeUnmount(() => { selectionVersion++ })
const pointDetail = computed(() => {
  if (!isSingle.value) return null
  const point = selectedPoints.value[0]
  return localValue.value === null ? point : { ...point, value: localValue.value }
})

// 当前点的 5 个品质位(供 QualityIndicator 展示/编辑)
const quality = computed(() => localQuality.value ?? ({
  ov: pointDetail.value?.quality_ov ?? false,
  bl: pointDetail.value?.quality_bl ?? false,
  sb: pointDetail.value?.quality_sb ?? false,
  nt: pointDetail.value?.quality_nt ?? false,
  iv: pointDetail.value?.quality_iv ?? false,
}))
// OV 仅测量类(M_ME_*)适用
const isMeasured = computed(() => pointDetail.value?.asdu_type?.startsWith('M_ME') ?? false)
// M_ME_ND_1 不携带品质描述词:整组品质开关隐藏,只显示中性占位
const isNoQuality = computed(() => pointDetail.value?.asdu_type === 'M_ME_ND_1')
const hasCommandOptions = computed(() => {
  const type = pointDetail.value?.asdu_type ?? ''
  return type.startsWith('C_') && !type.startsWith('C_BO')
})
const isSetpoint = computed(() => pointDetail.value?.asdu_type.startsWith('C_SE') ?? false)
const qualifierLabel = computed(() =>
  isSetpoint.value ? t('valuePanel.qualifierQl') : t('valuePanel.qualifierQoc'),
)
const qualifierDescription = computed(() => {
  const qualifier = pointDetail.value?.command_qualifier
  if (qualifier == null) return t('valuePanel.qualifierAny')
  if (isSetpoint.value) {
    return qualifier === 0
      ? t('valuePanel.ql0')
      : t('valuePanel.qlOther', { value: qualifier })
  }
  const meanings: Record<number, string> = {
    0: t('valuePanel.qoc0'),
    1: t('valuePanel.qoc1'),
    2: t('valuePanel.qoc2'),
    3: t('valuePanel.qoc3'),
  }
  return meanings[qualifier] ?? t('valuePanel.qocReserved', { value: qualifier })
})
const executionModeDescription = computed(() => {
  const sbo = pointDetail.value?.select_before_operate
  if (sbo == null) return t('valuePanel.executionFlexible')
  return sbo ? t('valuePanel.executionSbo') : t('valuePanel.executionDirect')
})

async function toggleQuality(bit: keyof QualityBits) {
  const p = pointDetail.value
  if (!selectedServerId.value || selectedCA.value === null || !p || savingQuality.value) return
  const version = selectionVersion
  const previous = localQuality.value
  const next = { ...quality.value, [bit]: !quality.value[bit] }
  localQuality.value = next
  savingQuality.value = true
  try {
    await invoke('set_data_point_quality', {
      serverId: selectedServerId.value,
      commonAddress: selectedCA.value,
      ioa: p.ioa,
      asduType: p.asdu_type,
      ov: next.ov, bl: next.bl, sb: next.sb, nt: next.nt, iv: next.iv,
    })
  } catch (e) {
    if (version !== selectionVersion) return
    localQuality.value = previous
    await showAlert(String(e))
  } finally {
    if (version === selectionVersion) savingQuality.value = false
  }
}

const editValue = ref('')

function startEdit() {
  if (pointDetail.value) editValue.value = pointDetail.value.value
}

async function writeValue() {
  const point = pointDetail.value
  const value = editValue.value
  if (!selectedServerId.value || selectedCA.value === null || !point || !value.trim() || savingValue.value) return
  const version = selectionVersion
  savingValue.value = true
  try {
    await invoke('update_data_point', {
      serverId: selectedServerId.value,
      commonAddress: selectedCA.value,
      ioa: point.ioa,
      asduType: point.asdu_type,
      value,
    })
    if (version === selectionVersion) localValue.value = value
  } catch (e) {
    if (version === selectionVersion) await showAlert(String(e))
  } finally {
    if (version === selectionVersion) savingValue.value = false
  }
}

// ── 批量编辑(多选)──────────────────────────────────────────────
const batchQuality = ref<QualityBits>({ ov: false, bl: false, sb: false, nt: false, iv: false })
const batchValue = ref('')

// 选中点是否全同分类(批量写值前提),直接比对后端权威的 category 字段
const allSameCategory = computed(() => {
  const pts = selectedPoints.value
  if (pts.length === 0) return false
  const k = pts[0].category
  return pts.every((p) => p.category === k)
})
// 选中点是否全为测量类(OV 适用)
const allMeasured = computed(
  () => selectedPoints.value.length > 0 && selectedPoints.value.every((p) => p.asdu_type.startsWith('M_ME')),
)

function batchToggleQuality(bit: keyof QualityBits) {
  batchQuality.value = { ...batchQuality.value, [bit]: !batchQuality.value[bit] }
}

function batchTargets() {
  return selectedPoints.value.map((p) => ({ ioa: p.ioa, asdu_type: p.asdu_type }))
}

async function applyBatchQuality() {
  if (!selectedServerId.value || selectedCA.value === null || selectedPoints.value.length < 2) return
  const version = selectionVersion
  const q = batchQuality.value
  try {
    await invoke('batch_set_data_point_quality', {
      serverId: selectedServerId.value,
      commonAddress: selectedCA.value,
      points: batchTargets(),
      ov: q.ov, bl: q.bl, sb: q.sb, nt: q.nt, iv: q.iv,
    })
    if (version === selectionVersion && q === batchQuality.value) {
      batchQuality.value = { ov: false, bl: false, sb: false, nt: false, iv: false }
    }
  } catch (e) {
    if (version === selectionVersion) await showAlert(String(e))
  }
}

async function applyBatchValue() {
  if (!selectedServerId.value || selectedCA.value === null || selectedPoints.value.length < 2 || !batchValue.value || !allSameCategory.value) return
  const version = selectionVersion
  const value = batchValue.value
  try {
    await invoke('batch_update_data_points', {
      serverId: selectedServerId.value,
      commonAddress: selectedCA.value,
      points: batchTargets(),
      value,
    })
    if (version === selectionVersion && value === batchValue.value) batchValue.value = ''
  } catch (e) {
    if (version === selectionVersion) await showAlert(String(e))
  }
}

// 仅目标身份变化时丢弃草稿。轮询替换同一点的快照不打断单点或批量编辑。
watch([selectedServerId, selectedCA, selectedPoints], ([id, ca, points], [oldId, oldCA, oldPoints]) => {
  const changed = id !== oldId || ca !== oldCA || points.length !== oldPoints.length
    || points.some((p, i) => p.ioa !== oldPoints[i].ioa || p.asdu_type !== oldPoints[i].asdu_type)
  if (changed) {
    selectionVersion++
    savingValue.value = false
    savingQuality.value = false
    editValue.value = ''
    batchQuality.value = { ov: false, bl: false, sb: false, nt: false, iv: false }
    batchValue.value = ''
  } else if (points[0] === oldPoints[0]) return
  if (!savingQuality.value) localQuality.value = null
  if (!savingValue.value) localValue.value = null
})

function handleEditKeydown(e: KeyboardEvent) {
  if (e.key === 'Enter') {
    e.preventDefault()
    writeValue()
  } else if (e.key === 'Escape') {
    e.preventDefault()
    editValue.value = ''
  }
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

    <template v-else-if="isSingle && pointDetail">
      <!-- Single point detail -->
      <div class="detail-section">
        <div class="section-title">{{ t('valuePanel.sectionInfo') }}</div>
        <div class="detail-row">
          <span class="detail-label">IOA</span>
          <span class="detail-value mono">{{ pointDetail.ioa }}</span>
        </div>
        <div class="detail-row">
          <span class="detail-label">{{ t('valuePanel.asduType') }}</span>
          <span
            class="detail-value mono truncatable"
            :title="formatAsduTypeWithId(pointDetail.asdu_type)"
          >{{ formatAsduTypeWithId(pointDetail.asdu_type) }}</span>
        </div>
        <div class="detail-row">
          <span class="detail-label">{{ t('valuePanel.category') }}</span>
          <span
            class="detail-value"
            :title="localizeCategoryLabel(pointDetail.category)"
          >{{ localizeCategoryLabel(pointDetail.category) }}</span>
        </div>
        <div class="detail-row">
          <span class="detail-label">{{ t('valuePanel.name') }}</span>
          <span class="detail-value" :title="pointDetail.name || '-'">{{ pointDetail.name || '-' }}</span>
        </div>
        <div v-if="pointDetail.comment" class="detail-row">
          <span class="detail-label">{{ t('valuePanel.comment') }}</span>
          <span class="detail-value" :title="pointDetail.comment">{{ pointDetail.comment }}</span>
        </div>
        <div v-if="pointDetail.mapping_common_address != null" class="detail-row">
          <span class="detail-label">{{ t('valuePanel.mapping') }}</span>
          <span
            class="detail-value mono mapping-value"
            :title="`CA ${pointDetail.mapping_common_address} · IOA ${pointDetail.mapping_ioa} · ${formatAsduTypeWithId(pointDetail.mapping_asdu_type ?? '')}`"
          >
            CA {{ pointDetail.mapping_common_address }}
            · IOA {{ pointDetail.mapping_ioa }}
            · {{ formatAsduTypeWithId(pointDetail.mapping_asdu_type ?? '') }}
          </span>
        </div>
        <template v-if="hasCommandOptions">
          <div class="detail-row">
            <span class="detail-label">{{ qualifierLabel }}</span>
            <span class="detail-value" :title="qualifierDescription">{{ qualifierDescription }}</span>
          </div>
          <div class="detail-row">
            <span class="detail-label">{{ t('valuePanel.executionMode') }}</span>
            <span class="detail-value" :title="executionModeDescription">{{ executionModeDescription }}</span>
          </div>
        </template>
      </div>

      <div class="detail-section">
        <div class="section-title">{{ t('valuePanel.sectionCurrent') }}</div>
        <div class="detail-row">
          <span class="detail-label">{{ t('valuePanel.value') }}</span>
          <span class="detail-value mono editable" @click="startEdit">{{ formatDataPointValue(pointDetail, t) }}</span>
        </div>
        <div class="detail-row quality-row">
          <span class="detail-label">{{ t('valuePanel.quality') }}</span>
          <span class="detail-value">
            <span v-if="isNoQuality" class="quality-na">{{ t('valuePanel.qualityNa') }}</span>
            <QualityIndicator v-else :quality="quality" :editable="!savingQuality" :show-ov="isMeasured" @toggle="toggleQuality" />
          </span>
        </div>
        <div class="detail-row">
          <span class="detail-label">{{ t('valuePanel.timestamp') }}</span>
          <span class="detail-value mono" :title="pointDetail.timestamp || '-'">{{ pointDetail.timestamp || '-' }}</span>
        </div>
      </div>

      <div class="detail-section">
        <div class="section-title">{{ t('valuePanel.sectionWrite') }}</div>
        <div class="write-row value-write-row">
          <input
            v-model="editValue"
            class="write-input"
            type="text"
            :placeholder="t('valuePanel.valuePlaceholder')"
            @keydown="handleEditKeydown"
          />
          <button class="write-btn" :disabled="savingValue || !editValue.trim()" @click="writeValue">{{ t('valuePanel.write') }}</button>
        </div>
      </div>
    </template>

    <template v-else>
      <!-- Multiple selection: 批量编辑 -->
      <div class="multi-info">
        <div class="detail-section">
          <div class="section-title">{{ t('valuePanel.sectionMultiSelect') }}</div>
          <div class="detail-row">
            <span class="detail-label">{{ t('valuePanel.countLabel') }}</span>
            <span class="detail-value">{{ selectedPoints.length }} {{ t('table.countSuffix') }}</span>
          </div>

          <!-- 批量品质 -->
          <div class="detail-row quality-row">
            <span class="detail-label">{{ t('valuePanel.quality') }}</span>
            <span class="detail-value">
              <QualityIndicator :quality="batchQuality" editable :show-ov="allMeasured" @toggle="batchToggleQuality" />
            </span>
          </div>
          <div class="write-row">
            <button class="write-btn" @click="applyBatchQuality">{{ t('valuePanel.applyQuality') }}</button>
          </div>

          <!-- 批量写值(仅同分类启用)-->
          <div class="write-row value-write-row">
            <input
              v-model="batchValue"
              class="write-input"
              type="text"
              :placeholder="t('valuePanel.valuePlaceholder')"
              :disabled="!allSameCategory"
            />
            <button class="write-btn" :disabled="!allSameCategory" @click="applyBatchValue">
              {{ t('valuePanel.applyValue') }}
            </button>
          </div>
          <div v-if="!allSameCategory" class="batch-hint">{{ t('valuePanel.batchValueMixedHint') }}</div>

          <div class="ioa-list">
            <span v-for="p in selectedPoints" :key="`${p.ioa}-${p.asdu_type}`" class="ioa-chip">
              {{ p.ioa }}
            </span>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.value-panel {
  padding: 0;
  min-width: 0;
  font-size: 13px;
  container-type: inline-size;
}

.panel-header {
  padding: 8px 12px;
  font-size: 11px;
  text-transform: uppercase;
  color: var(--c-overlay0);
  letter-spacing: 0.5px;
}

.detail-section {
  padding: 8px 0;
  border-bottom: 1px solid var(--c-surface0);
}

.section-title {
  padding: 4px 16px;
  font-size: 11px;
  color: var(--c-blue);
  text-transform: uppercase;
  font-weight: 600;
}

.detail-row {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 10px;
  min-width: 0;
  padding: 4px 16px;
}

.detail-label {
  color: var(--c-overlay0);
  font-size: 12px;
  flex: 0 1 45%;
  min-width: 0;
  overflow-wrap: anywhere;
}

.detail-value {
  flex: 1 1 55%;
  min-width: 0;
  color: var(--c-text);
  font-size: 12px;
  line-height: 1.4;
  text-align: right;
  overflow-wrap: anywhere;
}

.detail-value.truncatable {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.detail-value.mono {
  font-family: var(--font-mono);
}

.detail-value.mapping-value {
  white-space: normal;
}

.detail-value.editable {
  cursor: pointer;
  border-radius: 3px;
  padding: 0 4px;
  user-select: none;
}

.detail-value.editable:hover {
  background: var(--c-surface0);
}

.quality-na {
  color: var(--c-overlay0);
  font-size: 12px;
  font-style: italic;
}

.quality-badge {
  display: inline-block;
  padding: 1px 8px;
  border-radius: 3px;
  font-size: 11px;
  font-weight: 600;
}

.quality-badge.ok {
  background: var(--c-green);
  color: var(--c-base);
}

.quality-badge.invalid {
  background: var(--c-red);
  color: var(--c-base);
}

.write-row {
  display: flex;
  gap: 6px;
  padding: 6px 16px;
}

.value-write-row {
  flex-direction: column;
}

.value-write-row .write-input {
  width: 100%;
}

.value-write-row .write-btn {
  align-self: flex-end;
}

.write-input {
  min-width: 0;
  padding: 6px 10px;
  background: var(--c-crust);
  border: 1px solid var(--c-surface1);
  border-radius: 6px;
  color: var(--c-text);
  font-family: var(--font-mono);
  font-size: 13px;
  outline: none;
  box-sizing: border-box;
}

.write-input:focus {
  border-color: var(--c-blue);
}

.write-btn {
  padding: 6px 14px;
  background: var(--c-blue);
  color: var(--c-base);
  border: none;
  border-radius: 6px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}

@container (max-width: 240px) {
  .quality-row {
    flex-direction: column;
    gap: 4px;
  }

  .quality-row .detail-label,
  .quality-row .detail-value {
    flex-basis: auto;
    max-width: 100%;
  }

  .quality-row .detail-value {
    align-self: stretch;
    overflow: visible;
    text-align: left;
  }
}

.write-btn:hover {
  background: var(--c-sapphire);
}

.write-btn:disabled,
.write-input:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.batch-hint {
  padding: 2px 16px 6px;
  font-size: 11px;
  color: var(--c-overlay0);
}

.ioa-list {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 6px 16px;
}

.ioa-chip {
  padding: 2px 8px;
  background: var(--c-surface0);
  border-radius: 4px;
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--c-blue);
}
</style>
