import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { mount, shallowMount } from '@vue/test-utils'
import { nextTick, ref } from 'vue'
import App from '../src/App.vue'
import DataTable from '../src/components/DataTable.vue'
import ValuePanel from '../src/components/ValuePanel.vue'
import Splitter from '@shared/components/Splitter.vue'

vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }))
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve([])) }))

describe('Master/Slave layout consistency', () => {
  beforeEach(() => {
    localStorage.clear()
  })
  const initialSize = { innerWidth: window.innerWidth, innerHeight: window.innerHeight }
  afterEach(() => { Object.assign(window, initialSize) })

  it('reserves table space on startup and resize without overwriting the wide-screen layout', async () => {
    localStorage.setItem('iec104master.layout.treeWidth', '480')
    localStorage.setItem('iec104master.layout.panelWidth', '600')
    localStorage.setItem('iec104.logPanel.height', '840')
    Object.assign(window, { innerWidth: 800, innerHeight: 600 })
    const wrapper = shallowMount(App)
    const [tree, panel, log] = wrapper.findAllComponents(Splitter)
    const sides = () => tree!.props('modelValue') + panel!.props('modelValue')
    expect(sides()).toBe(472)
    expect(log!.props('modelValue')).toBe(420)
    expect(tree!.props('max')).toBe(tree!.props('modelValue'))
    expect(panel!.props('max')).toBe(panel!.props('modelValue'))

    Object.assign(window, { innerWidth: 1600, innerHeight: 1200 })
    window.dispatchEvent(new Event('resize'))
    await nextTick()
    expect(sides()).toBe(1080)
    expect(log!.props('modelValue')).toBe(840)
    expect(log!.props('max')).toBe(840)

    Object.assign(window, { innerWidth: 800, innerHeight: 600 })
    window.dispatchEvent(new Event('resize'))
    await nextTick()
    expect(sides()).toBe(472)
    expect(log!.props('max')).toBe(420)
    expect(localStorage.getItem('iec104master.layout.panelWidth')).toBe('600')
    const panelSize = panel!.props('modelValue')
    tree!.vm.$emit('update:modelValue', 180)
    await nextTick()
    expect(panel!.props('modelValue')).toBe(panelSize)
    expect(localStorage.getItem('iec104master.layout.treeWidth')).toBe('180')
    wrapper.unmount()
  })

  it('uses the shared persisted left, right, and log splitters', () => {
    localStorage.setItem('iec104master.layout.treeWidth', '320')
    localStorage.setItem('iec104master.layout.panelWidth', '360')
    localStorage.setItem('iec104.logPanel.height', '240')
    const wrapper = shallowMount(App)
    const vm = wrapper.vm as unknown as {
      treeWidth: number
      panelWidth: number
      logHeight: number
    }

    expect(vm.treeWidth).toBe(320)
    expect(vm.panelWidth).toBe(360)
    expect(vm.logHeight).toBe(240)
    expect(wrapper.findAllComponents(Splitter)).toHaveLength(3)
    expect(wrapper.find('.app-layout').attributes('style')).toContain('--tree-w: 320px')
    expect(wrapper.find('.app-layout').attributes('style')).toContain('--panel-w: 360px')
    wrapper.unmount()
  })

  it('uses guided empty states in the table and point-details panel', () => {
    const commonProvide = {
      selectedConnectionId: ref<string | null>(null),
      selectedCA: ref<number | null>(null),
      selectedCategory: ref<string | null>(null),
      selectedPoints: ref([]),
      dataRefreshKey: ref(0),
      changedCategories: ref(new Map()),
      categoryCounts: ref(new Map()),
    }
    const table = mount(DataTable, { global: { provide: commonProvide } })
    const panel = mount(ValuePanel, { global: { provide: commonProvide } })

    expect(table.find('.empty-state-title').text()).toBe('Select a connection to view data')
    expect(table.find('.empty-state-hint').text()).toContain('navigation tree')
    expect(panel.find('.panel-header').text()).toBe('Point Details')
    expect(panel.find('.empty-state-title').text()).toBe('No data point selected')
    expect(panel.find('.empty-state-hint').text()).toContain('Click any row')
    table.unmount()
    panel.unmount()
  })
})
