<script setup lang="ts">
import { ref, watch, inject, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { dialogKey } from '@shared/composables/useDialog'
import type { showAlert as ShowAlert } from '@shared/composables/useDialog'
import { useI18n } from '@shared/i18n'
import AppButton from '@shared/components/ui/AppButton.vue'
import AppIcon from '@shared/components/ui/AppIcon.vue'
import AppInput from '@shared/components/ui/AppInput.vue'
import { ASDU_TYPE_OPTIONS, findAsduTypeOption, formatAsduTypeWithId } from '../constants/asduTypes'
import { IOA_MAX } from './batchAdd/ioaRanges'
import type { DataPointInfo } from '../types'

const { t } = useI18n()
const { showAlert } = inject<{ showAlert: typeof ShowAlert }>(dialogKey)!

interface Props {
  visible: boolean
  serverId: string
  commonAddress: number
  point?: DataPointInfo | null
  /** 当前左树选中的分类稳定键;提供时新增点位的类型下拉只显示该分类的类型。 */
  category?: string | null
  /** 本站(当前 CA)已有点位,用于同 CASDU 跨类型重复 IOA 警告(issue #28)。 */
  existingPoints?: ReadonlyArray<Pick<DataPointInfo, 'ioa' | 'asdu_type' | 'category'>>
}

const props = defineProps<Props>()
const emit = defineEmits<{
  close: []
  added: [point: { ioa: number; asdu_type: string }]
}>()

// 新增和编辑都只显示当前分类内、运行值表示兼容的类型。这样修改 Type
// 只迁移 NA/TA/TB 等传输格式，不会把 SinglePoint 误改成测量值。
const ASDU_TYPES = computed(() => {
  const category = isEditing.value
    ? props.point?.category
    : props.category
  const source = category
    ? ASDU_TYPE_OPTIONS.filter(o => o.category === category)
    : ASDU_TYPE_OPTIONS
  return source.map(o => ({ value: o.value, label: t(o.labelKey), typeId: o.typeId }))
})

const formIoa = ref<number | undefined>(undefined)
const formAsduType = ref('MSpNa1')
const formName = ref('')
const formComment = ref('')
// QU/QL 限定词按钮组:any=不限制;0..3 为标准 QU 预设;custom 走数字输入。
const formQualifierChoice = ref<'any' | '0' | '1' | '2' | '3' | 'custom'>('any')
const formQualifierCustom = ref<number | undefined>(undefined)
const formSbo = ref<boolean | undefined>(undefined)
interface MappingTarget { common_address: number; ioa: number; asdu_type: string; name: string }
const mappingTargets = ref<MappingTarget[]>([])
const mappingKey = ref('')
const isSaving = ref(false)
const isEditing = computed(() => Boolean(props.point))

// 当前所选类型的显示文案:与下拉一致的「本地化名 · TypeID」。
const currentTypeLabel = computed(() => {
  const opt = findAsduTypeOption(formAsduType.value)
  return opt ? `${t(opt.labelKey)} · ${opt.typeId}` : formAsduType.value
})

// 同 (IOA, 类型) 重复(issue #28):后端 add_point_strict 会拒绝(旧实现静默覆盖,
// 名称/备注/QU-QL/S-E/映射被整份冲掉)。这里前置拦截并禁用确认按钮 —— 与下面
// 「跨类型共用 IOA」的橙色警示区分:跨类型=允许但警示,同类型=拒绝。
// 编辑模式只排除原始 `(IOA, Type)` 自身；若在相同 IOA 改成一个已经
// 存在的目标 Type，仍必须识别并阻止覆盖。
const sameTypeDupExists = computed<boolean>(() => {
  const ioa = formIoa.value
  if (typeof ioa !== 'number' || !Number.isInteger(ioa)) return false
  const self = findAsduTypeOption(formAsduType.value)
  if (!self) return false
  return (props.existingPoints ?? []).some(
    p => {
      const existingType = findAsduTypeOption(p.asdu_type)?.value
      const isOriginalSelf = isEditing.value
        && props.point
        && p.ioa === props.point.ioa
        && existingType === normalizeAsduType(props.point.asdu_type)
      return !isOriginalSelf && p.ioa === ioa && existingType === self.value
    },
  )
})

// 同 CASDU 跨类型重复 IOA 警告(issue #28,不阻断保存)。
// 同方向且不同分类的已有点共用该 IOA 才提示;NA/TA/TB 同分类变体与
// 控制↔监视配对(兼容自动映射)不算。编辑时自身同分类,天然被排除。
const dupIoaTypes = computed<string | null>(() => {
  const ioa = formIoa.value
  if (ioa === undefined || ioa === null) return null
  const opt = findAsduTypeOption(formAsduType.value)
  if (!opt) return null
  const dir = formAsduType.value.startsWith('C') ? 'c' : 'm'
  const clashes = (props.existingPoints ?? [])
    .filter(p =>
      p.ioa === ioa
      && (p.asdu_type.startsWith('C_') ? 'c' : 'm') === dir
      && p.category !== opt.category)
    .map(p => formatAsduTypeWithId(p.asdu_type))
  return clashes.length ? clashes.join(', ') : null
})
const isControlType = computed(() => formAsduType.value.startsWith('C'))
const isBitstringType = computed(() => formAsduType.value.startsWith('CBo'))
const isSetpointType = computed(() => formAsduType.value.startsWith('CSe'))
const qualifierMax = computed(() => isSetpointType.value ? 127 : 31)
// 设定值 (QL) 没有短脉冲/长脉冲语义,预设只保留 0;命令 (QU) 提供 0..3。
const qualifierPresets = computed(() =>
  isSetpointType.value
    ? [{ key: '0' as const, label: t('pointModal.ql0') }]
    : [
        { key: '0' as const, label: t('pointModal.qu0') },
        { key: '1' as const, label: t('pointModal.qu1') },
        { key: '2' as const, label: t('pointModal.qu2') },
        { key: '3' as const, label: t('pointModal.qu3') },
      ]
)
const qualifierValue = computed<number | null>(() => {
  switch (formQualifierChoice.value) {
    case 'any': return null
    case 'custom':
      return typeof formQualifierCustom.value === 'number' ? formQualifierCustom.value : null
    default: return Number(formQualifierChoice.value)
  }
})

function qualifierChoiceFor(q: number | null | undefined): typeof formQualifierChoice.value {
  if (q == null) return 'any'
  const presets = isSetpointType.value ? [0] : [0, 1, 2, 3]
  return presets.includes(q) ? (String(q) as '0' | '1' | '2' | '3') : 'custom'
}

function targetKey(target: Pick<MappingTarget, 'common_address' | 'ioa' | 'asdu_type'>) {
  return `${target.common_address}|${target.ioa}|${target.asdu_type}`
}

// 后端 DataPointInfo.asdu_type 为显示名(如 "C_BO_NA_1"),表单/选项用 PascalCase
// 枚举名(如 "CBoNa1");去掉分隔符后忽略大小写匹配归一化,未匹配时原样返回。
function normalizeAsduType(raw: string): string {
  const key = raw.replace(/[^a-z0-9]/gi, '').toLowerCase()
  return ASDU_TYPE_OPTIONS.find(o => o.value.toLowerCase() === key)?.value ?? raw
}

async function loadMappingTargets() {
  if (!props.visible || !isControlType.value) {
    mappingTargets.value = []
    mappingKey.value = ''
    return
  }
  try {
    mappingTargets.value = await invoke<MappingTarget[]>('list_control_mapping_targets', {
      serverId: props.serverId,
      sourceAsduType: formAsduType.value,
    })
  } catch (e) {
    mappingTargets.value = []
    await showAlert(String(e))
  }
}

watch(() => props.visible, (visible) => {
  if (visible) {
    const point = props.point
    formIoa.value = point?.ioa
    const prevAsduType = formAsduType.value
    formAsduType.value = point
      ? normalizeAsduType(point.asdu_type)
      : (ASDU_TYPES.value[0]?.value ?? 'MSpNa1')
    formName.value = point?.name ?? ''
    formComment.value = point?.comment ?? ''
    formQualifierChoice.value = qualifierChoiceFor(point?.command_qualifier)
    formQualifierCustom.value = formQualifierChoice.value === 'custom'
      ? point?.command_qualifier ?? undefined
      : undefined
    formSbo.value = point?.select_before_operate ?? undefined
    mappingKey.value = point?.mapping_common_address != null
      && point.mapping_ioa != null
      && point.mapping_asdu_type
      ? targetKey({
          common_address: point.mapping_common_address,
          ioa: point.mapping_ioa,
          asdu_type: point.mapping_asdu_type,
        })
      : ''
    isSaving.value = false
    // formAsduType 变化时由其 watcher 触发加载,这里只补未变化的情况,避免重复请求
    if (formAsduType.value === prevAsduType) loadMappingTargets()
  }
}, { immediate: true })

watch(formAsduType, () => {
  if (!isEditing.value) mappingKey.value = ''
  loadMappingTargets()
})

const mapping = computed(() => {
  if (!mappingKey.value) return null
  const [commonAddress, ioa, asduType] = mappingKey.value.split('|')
  return {
    common_address: Number(commonAddress),
    ioa: Number(ioa),
    asdu_type: asduType,
  }
})

// 连续添加沿用批量添加的避让规则，保留同类时标变体和控制/监视配对。
function nextIoa(ioa: number, asduType: string) {
  const type = findAsduTypeOption(asduType)
  if (!type) return undefined
  let next = ioa + 1
  // 父组件按 IOA 升序传入本站点表。
  for (const point of props.existingPoints ?? []) {
    if (point.ioa < next) continue
    if (point.ioa > next) break
    const other = findAsduTypeOption(point.asdu_type)
    if (other && other.value[0] === type.value[0]
      && (other.value === type.value || other.category !== type.category)) next++
  }
  return next <= IOA_MAX ? next : undefined
}

async function handleConfirm() {
  if (isSaving.value) return
  // v-model.number 清空输入框时给出 ''(空串)而非 undefined,小数也能通过
  // number 输入;这两类值穿透后会落到后端 serde 的原始报错,须在表单层拦截。
  if (
    typeof formIoa.value !== 'number' ||
    !Number.isInteger(formIoa.value) ||
    formIoa.value < 0 ||
    formIoa.value > IOA_MAX
  ) {
    await showAlert(t('errors.invalidIoa'))
    return
  }
  // 同 (IOA, 类型) 重复:后端会拒绝,这里先给出明确提示(enter 键也走这条路)。
  if (sameTypeDupExists.value) {
    await showAlert(t('pointModal.dupIoaSameTypeError', { type: currentTypeLabel.value }))
    return
  }
  const isCommandOptions = isControlType.value && !isBitstringType.value
  if (isCommandOptions && formQualifierChoice.value === 'custom') {
    const q = formQualifierCustom.value
    if (typeof q !== 'number' || q < 0 || q > qualifierMax.value) {
      await showAlert(t('pointModal.qualifierHint'))
      return
    }
  }
  isSaving.value = true
  try {
    const request: Record<string, unknown> = {
        server_id: props.serverId,
        common_address: props.commonAddress,
        // 编辑模式 ioa 是定位键(原地址),改址走 new_ioa(issue #28:IOA 可编辑)。
        ioa: isEditing.value ? props.point!.ioa : formIoa.value,
        asdu_type: isEditing.value
          ? normalizeAsduType(props.point!.asdu_type)
          : formAsduType.value,
        name: formName.value || null,
        comment: formComment.value || null,
        mapping: mapping.value,
        command_qualifier: isCommandOptions ? qualifierValue.value : null,
        select_before_operate: isCommandOptions ? formSbo.value ?? null : null,
    }
    if (isEditing.value) {
      request.new_ioa = formIoa.value
      request.new_asdu_type = formAsduType.value
    }
    const saved = { ioa: formIoa.value, asdu_type: formAsduType.value }
    await invoke(isEditing.value ? 'update_data_point_definition' : 'add_data_point', { request })
    if (!isEditing.value) formIoa.value = nextIoa(saved.ioa, saved.asdu_type)
    emit('added', saved)
  } catch (e) {
    await showAlert(String(e))
  } finally {
    isSaving.value = false
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="dialog-pop">
    <div v-if="visible" class="modal-backdrop dialog-blur">
      <div class="modal">
        <div class="modal-header">
          <span class="modal-title">{{ isEditing ? t('pointModal.editTitle') : t('pointModal.title') }}</span>
          <AppButton variant="ghost" icon="x" class="btn-close" :disabled="isSaving" :aria-label="t('common.cancel')" @click="$emit('close')" />
        </div>

        <fieldset class="modal-body" :disabled="isSaving">
          <div class="form-group">
            <label class="form-label">{{ t('pointModal.ioaLabel') }}</label>
            <input
              v-model.number="formIoa"
              type="number"
              class="form-input"
              min="0"
              :max="IOA_MAX"
              :placeholder="t('pointModal.ioaPlaceholder')"
              @keyup.enter="handleConfirm"
            />
            <div v-if="isEditing" class="form-hint">{{ t('pointModal.ioaEditHint') }}</div>
            <div v-if="sameTypeDupExists" class="form-hint form-hint--error">
              <AppIcon name="x" :size="12" /> {{ t('pointModal.dupIoaSameTypeError', { type: currentTypeLabel }) }}
            </div>
            <div v-else-if="dupIoaTypes" class="form-hint form-hint--warn">
              <AppIcon name="warning" :size="12" /> {{ t('pointModal.dupIoaWarn', { types: dupIoaTypes }) }}
            </div>
          </div>

          <div class="form-group">
            <label class="form-label">{{ t('pointModal.asduTypeLabel') }}</label>
            <select v-model="formAsduType" class="form-select">
              <option v-for="opt in ASDU_TYPES" :key="opt.value" :value="opt.value">
                {{ opt.label }} · {{ opt.typeId }}
              </option>
            </select>
          </div>

          <div class="form-group">
            <label class="form-label">{{ t('pointModal.nameLabel') }}</label>
            <AppInput v-model="formName" class="form-input" :placeholder="t('pointModal.namePlaceholder')" />
          </div>

          <div class="form-group">
            <label class="form-label">{{ t('pointModal.commentLabel') }}</label>
            <AppInput v-model="formComment" class="form-input" :placeholder="t('pointModal.commentPlaceholder')" />
          </div>

          <template v-if="isControlType && !isBitstringType">
            <div class="form-group">
              <label class="form-label">{{ t('pointModal.qualifierLabel') }}</label>
              <div class="radio-group">
                <label class="radio-item">
                  <input v-model="formQualifierChoice" type="radio" value="any" />
                  <span>{{ t('pointModal.quAny') }}</span>
                </label>
                <label v-for="preset in qualifierPresets" :key="preset.key" class="radio-item">
                  <input v-model="formQualifierChoice" type="radio" :value="preset.key" />
                  <span>{{ preset.label }}</span>
                </label>
                <label class="radio-item">
                  <input v-model="formQualifierChoice" type="radio" value="custom" />
                  <span>{{ t('pointModal.quCustom') }}</span>
                  <input
                    v-if="formQualifierChoice === 'custom'"
                    v-model.number="formQualifierCustom"
                    type="number"
                    class="form-input radio-custom-input"
                    min="0"
                    :max="qualifierMax"
                    :placeholder="`0..${qualifierMax}`"
                  />
                </label>
              </div>
              <div class="form-hint">{{ t('pointModal.qualifierHint') }}</div>
            </div>
            <div class="form-group">
              <label class="form-label">{{ t('pointModal.executionModeLabel') }}</label>
              <div class="radio-group">
                <label class="radio-item">
                  <input v-model="formSbo" type="radio" :value="undefined" />
                  <span>{{ t('pointModal.executionModeFlexible') }}</span>
                </label>
                <label class="radio-item">
                  <input v-model="formSbo" type="radio" :value="false" />
                  <span>{{ t('pointModal.executionModeDirect') }}</span>
                </label>
                <label class="radio-item">
                  <input v-model="formSbo" type="radio" :value="true" />
                  <span>{{ t('pointModal.executionModeSbo') }}</span>
                </label>
              </div>
            </div>
          </template>

          <div v-if="isControlType" class="form-group">
            <label class="form-label">{{ t('pointModal.mappingLabel') }}</label>
            <select v-model="mappingKey" class="form-select">
              <option value="">{{ t('pointModal.mappingNone') }}</option>
              <option v-for="target in mappingTargets" :key="targetKey(target)" :value="targetKey(target)">
                CA {{ target.common_address }} · IOA {{ target.ioa }} · {{ target.asdu_type }}{{ target.name ? ` · ${target.name}` : '' }}
              </option>
            </select>
            <div class="form-hint">{{ t('pointModal.mappingHint') }}</div>
          </div>
        </fieldset>

        <div class="modal-footer">
          <AppButton class="btn-secondary" :disabled="isSaving" @click="$emit('close')">{{ t('common.cancel') }}</AppButton>
          <!-- 快速成功时，双击的第二下不能把顺延后的地址也提交。 -->
          <AppButton variant="primary" class="btn-primary" :disabled="isSaving || sameTypeDupExists" @click="$event.detail <= 1 && handleConfirm()">
            {{ isSaving ? t('pointModal.saving') : (isEditing ? t('pointModal.save') : t('pointModal.add')) }}
          </AppButton>
        </div>
      </div>
    </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.modal-backdrop {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 2000;
}

.modal {
  background: var(--c-base);
  border: 1px solid var(--c-surface1);
  border-radius: 8px;
  width: 420px;
  max-width: 90vw;
  max-height: 90vh;
  /* issue #28:长表单时标题/按钮不随内容滚走 —— 滚动收进 .modal-body */
  display: flex;
  flex-direction: column;
  overflow: hidden;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
}

.modal-header {
  flex-shrink: 0;
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 16px 20px;
  border-bottom: 1px solid var(--c-surface0);
}

.modal-title {
  font-size: 16px;
  font-weight: 600;
  color: var(--c-text);
}

.btn-close {
  padding: 2px 4px;
}

.modal-body {
  margin: 0;
  border: 0;
  min-width: 0;
  padding: 20px;
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
}

.form-group {
  margin-bottom: 16px;
}

.form-label {
  display: block;
  font-size: 13px;
  color: var(--c-overlay0);
  margin-bottom: 6px;
}

/* 数字输入与下拉仍是原生控件,样式对齐 AppInput(AppInput 文本框自带样式) */
.form-input[type='number'],
.form-select {
  width: 100%;
  padding: 6px var(--space-2);
  background: var(--bg-panel);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-md);
  color: var(--text-primary);
  font-family: inherit;
  font-size: var(--text-md);
  box-sizing: border-box;
}

.form-input[type='number']:focus,
.form-select:focus {
  outline: none;
  border-color: var(--accent);
}

.form-hint {
  margin-top: 6px;
  color: var(--text-muted);
  font-size: 11px;
  line-height: 1.4;
}

.form-hint--error,
.form-hint--warn {
  display: flex;
  align-items: center;
  gap: 4px;
}

/* 同 CASDU 跨类型重复 IOA 警告(不阻断保存) */
.form-hint--warn {
  color: var(--warning);
}

/* 同 (IOA, 类型) 重复:阻断保存 */
.form-hint--error {
  color: var(--danger);
}

.radio-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.radio-item {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  color: var(--c-text);
  cursor: pointer;
}

.radio-item input[type='radio'] {
  accent-color: var(--accent);
  margin: 0;
}

.radio-custom-input {
  width: 110px;
  padding: 4px 8px;
  font-size: 13px;
}

.modal-footer {
  flex-shrink: 0;
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 16px 20px;
  border-top: 1px solid var(--c-surface0);
}
</style>
