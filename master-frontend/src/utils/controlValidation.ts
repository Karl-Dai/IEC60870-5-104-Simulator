import { useI18n } from '@shared/i18n'
import type { CommandType, ControlCommandRequest } from '../types'

export function qualifierMax(type: CommandType) {
  return type.startsWith('setpoint_') ? 127 : 31
}

// Number inputs can yield an empty string. Check before narrowing fields to
// their wire widths, including when Enter bypasses native form validation.
export function controlValidationError(request: ControlCommandRequest): string {
  const { t } = useI18n()
  const { command_type: type, value, ioa, common_address: ca, cot, qualifier } = request
  function integer(field: string, n: number, min: number, max: number) {
    if (Number.isInteger(n) && n >= min && n <= max) return ''
    return t('control.integerRange', { field, min, max })
  }
  const error = integer('CA', ca, 1, 65534) || integer('IOA', ioa, 0, 16777215)
    || integer('COT', cot ?? 6, 0, 63)
    || integer(type.startsWith('setpoint_') ? 'QL' : 'QU', qualifier ?? 0, 0, qualifierMax(type))
  if (error) return error
  const n = value.trim() ? Number(value) : NaN
  if (type === 'bitstring') return integer(t('control.valueLabel'), n, 0, 0xFFFFFFFF)
  if (type === 'setpoint_normalized' || type === 'setpoint_scaled') {
    return integer(t('control.valueLabel'), n, -32768, 32767)
  }
  if (type === 'setpoint_float' && !Number.isFinite(Math.fround(n))) return t('control.invalidFloat')
  return ''
}
