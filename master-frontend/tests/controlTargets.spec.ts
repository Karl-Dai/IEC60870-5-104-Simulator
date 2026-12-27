import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { nextTick, ref } from 'vue'
import { useI18n } from '@shared/i18n'
import ControlDialog from '../src/components/ControlDialog.vue'
import DataTable from '../src/components/DataTable.vue'
import ValuePanel from '../src/components/ValuePanel.vue'
import type { ReceivedDataPointInfo } from '../src/types'

const invoke = vi.fn()
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }))

const confirmed = { steps: [{ action: 'execute_confirmed' }], duration_ms: 45 }
const point = (ioa: number, category = 'single_point', value = 'ON', asdu_type = 'M_SP_NA_1') =>
  ({ ioa, category, value, asdu_type, common_address: 2 } as ReceivedDataPointInfo)
const floatPoint = point(102, 'float_measured', '12.5', 'M_ME_NC_1')
let points: ReceivedDataPointInfo[]
const send = vi.fn()
const wrappers: VueWrapper[] = []

beforeEach(() => {
  localStorage.clear()
  useI18n().setLocale('en-US')
  points = [point(101), floatPoint]
  send.mockReset().mockResolvedValue(confirmed)
  invoke.mockReset().mockImplementation(async (cmd, args) => {
    if (cmd === 'list_connections') return [{ id: 'A', common_addresses: [1, 2] }]
    if (cmd === 'get_received_data_since') return { points, seq: 1 }
    if (cmd === 'send_control_command') return send(args.request)
    throw Error(cmd)
  })
})
afterEach(() => { wrappers.splice(0).forEach(w => w.unmount()) })

async function table() {
  const provide = {
    selectedConnectionId: ref('A'), selectedCA: ref(null), selectedCategory: ref(null),
    dataRefreshKey: ref(0), changedCategories: ref(new Map()), categoryCounts: ref(new Map()),
  }
  const wrapper = mount(DataTable, { global: { provide, stubs: { Teleport: true, Transition: false } } })
  wrappers.push(wrapper)
  await flushPromises()
  return { wrapper, ...provide }
}

async function openControl() {
  const { wrapper } = await table()
  await wrapper.findAll('tbody tr')[1].trigger('contextmenu')
  await wrapper.findAll('.ctx-item')[1].trigger('click')
  await flushPromises()
  return wrapper
}

describe('control target and confirmation', () => {
  it('distinguishes identical IOAs and types across stations before sending', async () => {
    points = [{ ...floatPoint, common_address: 1 }, floatPoint]
    const { wrapper } = await table()
    expect(wrapper.findAll('tbody td.col-ca').map(cell => cell.text())).toEqual(['1', '2'])
    await wrapper.findAll('tbody tr')[1].trigger('contextmenu')
    expect(wrapper.find('.context-menu').text()).toContain('CA 2 · IOA 102')
    expect(send).not.toHaveBeenCalled()
  })

  it('opens on the source CA despite a persisted CA, then keeps custom mode during entry', async () => {
    localStorage.setItem('iec104master.controlDialog.v1', JSON.stringify({ ca: 1, ioa: 999 }))
    const w = await openControl()
    expect((w.find('.form-row select').element as HTMLSelectElement).value).toBe('2')
    const submit = w.find('.modal-footer .app-btn-primary')
    await submit.trigger('click')
    await flushPromises()
    expect(send).toHaveBeenCalledWith(expect.objectContaining({ connection_id: 'A', ioa: 102, common_address: 2 }))
    await w.find('.form-row select').setValue('-1')
    const ca = w.find('input[max="65534"]')
    await ca.setValue(1)
    expect(w.find('input[max="65534"]').exists()).toBe(true)
    await ca.setValue(123)
    await submit.trigger('click')
    expect(send).toHaveBeenLastCalledWith(expect.objectContaining({ common_address: 123 }))
  })

  it.each([
    ['input[max="16777215"]', '16777217'], ['input[max="16777215"]', ''],
    ['.cot-input', '64'], ['.advanced input[max="127"]', '128'],
  ])('blocks invalid %s = %s on Enter and click', async (selector, value) => {
    const w = await openControl()
    await w.find(selector).setValue(value)
    await w.find(selector).trigger('keydown', { key: 'Enter' })
    await w.find('.modal-footer .app-btn-primary').trigger('click')
    expect(w.find('[role="alert"]').exists()).toBe(true)
    expect(send).not.toHaveBeenCalled()
  })

  it('never wraps invalid bitstrings and sends the exact unsigned value at the upper limit', async () => {
    const w = await openControl()
    await w.find('.form-label .app-select select').setValue('bitstring')
    const field = w.find('.bitstring-control input')
    for (const value of [-1, 1.1, 4294967296]) {
      await field.setValue(value)
      await field.trigger('keydown', { key: 'Enter' })
      expect(send).not.toHaveBeenCalled()
    }
    await field.setValue(4294967295)
    await field.trigger('keydown', { key: 'Enter' })
    expect(send).toHaveBeenCalledWith(expect.objectContaining({ value: '4294967295', bitstring: 4294967295 }))
  })

  it('forces execute on initial bitstring prefill even if the saved mode was SbO', async () => {
    localStorage.setItem('iec104master.controlDialog.v1', JSON.stringify({ controlMode: 'sbo' }))
    const w = mount(ControlDialog, {
      props: { visible: true, connectionId: 'A', commonAddress: 2, prefillIoa: 104, prefillCommandType: 'bitstring' },
      global: { stubs: { Teleport: true, Transition: false } },
    })
    wrappers.push(w)
    await w.find('.modal-footer .app-btn-primary').trigger('click')
    expect(send).toHaveBeenCalledWith(expect.objectContaining({ control_mode: 'execute', select: false }))
  })

  it('validates CA and the five-bit discrete qualifier before submitting', async () => {
    const w = await openControl()
    await w.find('.form-label .app-select select').setValue('single')
    await w.find('.form-row select').setValue('-1')
    const ca = w.find('input[max="65534"]')
    await ca.setValue('65535')
    const submit = w.find('.modal-footer .app-btn-primary')
    await submit.trigger('click')
    expect(w.find('[role="alert"]').text()).toContain('CA')
    await ca.setValue('65534')
    const qu = w.find('.advanced input[max="31"]')
    await qu.setValue(32)
    await submit.trigger('click')
    expect(w.find('[role="alert"]').text()).toContain('QU')
    expect(send).not.toHaveBeenCalled()
    await qu.setValue(31)
    await submit.trigger('click')
    expect(send).toHaveBeenCalledWith(expect.objectContaining({ qualifier: 31, common_address: 65534 }))
  })

  it('discards old context actions and scroll offsets when changing connections', async () => {
    points = Array.from({ length: 100 }, (_, i) => point(i))
    const { wrapper: w, selectedConnectionId } = await table()
    const scroll = w.find('.table-scroll')
    scroll.element.scrollTop = 2400
    await scroll.trigger('scroll')
    await w.find('tbody tr').trigger('contextmenu')
    expect(w.find('.context-menu').exists()).toBe(true)
    points = [point(201)]
    selectedConnectionId.value = 'B'
    await flushPromises()
    expect(w.find('.context-menu').exists()).toBe(false)
    expect(w.find('tbody td.col-ioa').text()).toBe('201')
    expect(send).not.toHaveBeenCalled()
  })

  it('shows a rejected context command and confirms a retry', async () => {
    const { wrapper: w } = await table()
    const execute = async () => {
      await w.find('tbody tr').trigger('contextmenu')
      await w.findAll('.ctx-item')[1].trigger('click')
      await flushPromises()
    }
    send.mockRejectedValueOnce('Control rejected')
    await execute()
    expect(w.find('[role="alert"]').text()).toContain('Control rejected')
    await execute()
    expect(w.find('[role="status"]').text()).toContain('Execution confirmed')
    expect(w.find('[role="alert"]').exists()).toBe(false)
  })

  it('refreshes the value and quality of the current selection on a delta', async () => {
    const { wrapper, dataRefreshKey } = await table()
    await wrapper.find('tbody tr').trigger('click')
    points = [{ ...points[0], value: 'OFF', quality_iv: true }]
    dataRefreshKey.value++
    await flushPromises()
    expect(wrapper.emitted('point-select')?.at(-1)).toEqual([points])
  })
})

describe('quick control', () => {
  function panel(initial: ReceivedDataPointInfo) {
    const selectedPoints = ref([initial])
    const w = mount(ValuePanel, { global: { provide: { selectedPoints, selectedConnectionId: ref('A') } } })
    wrappers.push(w)
    return { selectedPoints, w }
  }

  it('uses decimal bitstrings and always disables select-before-operate for bitstrings', async () => {
    const { w, selectedPoints } = panel(floatPoint)
    await w.find('input[type="checkbox"]').setValue(true)
    selectedPoints.value = [point(104, 'bitstring', '0x00FF0000', 'M_BO_NA_1')]
    await nextTick()
    expect(w.find('input[type="checkbox"]').exists()).toBe(false)
    expect((w.find('input[type="number"]').element as HTMLInputElement).value).toBe('16711680')
    await w.find('.ctrl-btn-primary').trigger('click')
    expect(send).toHaveBeenCalledWith(expect.objectContaining({ value: '16711680', select: false }))
  })

  it('sends raw NVA integers and blocks non-integer edits', async () => {
    const { w } = panel(point(103, 'normalized_measured', '16384', 'M_ME_NA_1'))
    const slider = w.find('.slider-input')
    expect(slider.attributes('min')).toBe('-32768')
    expect(slider.attributes('max')).toBe('32767')
    expect(slider.attributes('step')).toBe('1')
    await w.find('.number-sm').setValue('0.616')
    await w.find('.ctrl-btn-primary').trigger('click')
    expect(send).not.toHaveBeenCalled()
    await slider.setValue('-1234')
    await w.find('.ctrl-btn-primary').trigger('click')
    expect(send).toHaveBeenCalledWith(expect.objectContaining({ value: '-1234' }))
  })

  it('retains drafts, pending state and results across updates of the same point', async () => {
    const { w, selectedPoints } = panel(floatPoint)
    const input = w.find('input[type="number"]')
    await input.setValue('4.375')
    const refresh = async (value: string) => {
      selectedPoints.value = [{ ...floatPoint, value }]
      await nextTick()
      expect((input.element as HTMLInputElement).value).toBe('4.375')
    }
    await refresh('13.1')
    let finish!: (result: typeof confirmed) => void
    send.mockReturnValueOnce(new Promise(resolve => { finish = resolve }))
    await w.find('.ctrl-btn-primary').trigger('click')
    await refresh('13.2')
    expect(w.find('.ctrl-btn-primary').attributes('disabled')).toBeDefined()
    finish(confirmed)
    await flushPromises()
    await refresh('13.3')
    expect(w.find('.result-text').text()).toContain('Execution confirmed')
    selectedPoints.value = [{ ...floatPoint, ioa: 42, value: '75.2' }]
    await nextTick()
    expect((input.element as HTMLInputElement).value).toBe('75.2')
    expect(w.find('.result-text').exists()).toBe(false)
  })
})
