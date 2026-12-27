import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import App from '../src/App.vue'
import type { DataPointInfo } from '../src/types'

const invoke = vi.fn()
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }))
vi.mock('@tauri-apps/api/event', () => ({ listen: async () => () => {} }))

function point(ioa: number, value: string): DataPointInfo {
  return {
    ioa, value, name: 'P' + ioa, asdu_type: 'M_ME_NC_1', category: 'float_measured',
    quality_ov: false, quality_bl: false, quality_nt: false, quality_sb: false, quality_iv: false,
    comment: '', timestamp: null,
  }
}

let app: VueWrapper
let rows: DataPointInfo[]
const calls = (command: string) => invoke.mock.calls.filter(([cmd]) => cmd === command)
const row = (i: number) => app.findAll('.table-body tbody tr')[i]
const input = () => app.get<HTMLInputElement>('.value-panel .write-input')
const detail = () => app.get('.value-panel .detail-value.editable')

beforeEach(async () => {
  vi.useFakeTimers()
  rows = [point(101, '12.5'), point(102, '50')]
  invoke.mockReset().mockImplementation(async (command: string) => {
    if (command === 'list_servers') return [{ id: 's1', bind_address: '127.0.0.1', port: 2404, state: 'Running' }]
    if (command === 'list_stations') return [1, 2].map(common_address => ({ name: 'station', common_address, point_count: rows.length }))
    if (command === 'list_data_points_since') return { seq: 1, total_count: rows.length, points: rows }
    if (command === 'list_point_mutations') return []
    return null
  })
  app = mount(App, { global: { stubs: { Toolbar: true, LogPanel: true, Splitter: true } } })
  await flushPromises()
  await app.findAll('.station-node')[0].trigger('click')
  await flushPromises()
})

afterEach(() => {
  app.unmount()
  vi.useRealTimers()
})

describe('子站选区与详情', () => {
  it('使用同一个点位快照，切点清空写值草稿，旧写入不能覆盖当前点', async () => {
    await row(0).trigger('click')
    await detail().trigger('click')
    expect(input().element.value).toBe('12.5')
    let finish!: () => void
    invoke.mockImplementationOnce(() => new Promise<void>(resolve => { finish = resolve }))
    await app.get('.value-panel .write-btn').trigger('click')
    await row(1).trigger('click')
    expect(detail().text()).toBe('50')
    expect(input().element.value).toBe('')
    expect(app.get('.value-panel .write-btn').attributes('disabled')).toBeDefined()
    await app.get('.value-panel .q-iv').trigger('click')
    finish()
    await flushPromises()
    expect(calls('get_data_point')).toHaveLength(0)
    expect(calls('set_data_point_quality')[0][1]).toMatchObject({ ioa: 102, asduType: 'M_ME_NC_1', iv: true })
    expect(calls('update_data_point')[0][1]).toMatchObject({ ioa: 101, value: '12.5' })
    expect(detail().text()).toBe('50')
    expect(app.get('.value-panel .q-iv').classes()).toContain('lit')
  })

  it('增量刷新同步当前值和品质，保留正在输入的内容', async () => {
    await row(0).trigger('click')
    await input().setValue('27')
    rows[0] = { ...rows[0], value: '14.25', quality_nt: true }
    await vi.advanceTimersByTimeAsync(2000)
    expect(detail().text()).toBe('14.25')
    expect(app.get('.value-panel .q-nt').classes()).toContain('lit')
    expect(input().element.value).toBe('27')
    await detail().trigger('click')
    expect(input().element.value).toBe('14.25')
  })

  it('重选同一站时点表和详情一起取消选择，Delete 不再提交删除', async () => {
    await row(0).trigger('click')
    await app.findAll('.station-node')[0].trigger('click')
    await flushPromises()
    expect(app.find('tr.selected').exists()).toBe(false)
    expect(app.find('.value-panel .write-input').exists()).toBe(false)
    await app.get('.table-scroll-container').trigger('keydown', { key: 'Delete' })
    expect(calls('batch_remove_data_points')).toHaveLength(0)
  })

  it('切站关闭点表菜单，不把原站目标带入新站的删除请求', async () => {
    await row(0).trigger('contextmenu')
    expect(app.find('.data-point-table .context-menu').exists()).toBe(true)
    await app.findAll('.station-node')[1].trigger('click')
    await flushPromises()
    expect(app.find('.data-point-table .context-menu').exists()).toBe(false)
    await row(1).trigger('contextmenu')
    await app.get('.data-point-table .context-menu-item.danger').trigger('click')
    expect(calls('batch_remove_data_points')[0][1]).toEqual({
      serverId: 's1', commonAddress: 2, points: [{ ioa: 102, asdu_type: 'M_ME_NC_1' }],
    })
  })
})
