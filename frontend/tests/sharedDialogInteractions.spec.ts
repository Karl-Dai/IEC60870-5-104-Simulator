import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { invoke } from '@tauri-apps/api/core'
import AppDialog from '@shared/components/AppDialog.vue'
import ParseFrameDialog from '@shared/components/ParseFrameDialog.vue'
import { dialogCancel, showAlert, showConfirm, showPrompt, useDialogState } from '@shared/composables/useDialog'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

let wrapper: VueWrapper | undefined
const { state } = useDialogState()

function renderDialog() {
  wrapper = mount(AppDialog, { attachTo: document.body, global: { stubs: { teleport: true } } })
  return wrapper
}

afterEach(() => {
  while (state.value.visible) dialogCancel()
  wrapper?.unmount()
  document.body.replaceChildren()
  vi.clearAllMocks()
})

describe('shared dialog interactions', () => {
  it('focuses Cancel and leaves Enter to its native click, without confirming a deletion', async () => {
    const opener = document.createElement('button')
    document.body.appendChild(opener)
    opener.focus()
    const dialog = renderDialog()
    const choice = showConfirm('Delete?')
    await flushPromises()
    const cancel = dialog.get('.btn-secondary')
    expect(document.activeElement).toBe(cancel.element)
    await cancel.trigger('keydown', { key: 'Enter' })
    // jsdom does not synthesize the native button click after keydown.
    expect(state.value.visible).toBe(true)
    await cancel.trigger('click')
    expect(await choice).toBe(false)
    expect(document.activeElement).toBe(opener)
  })

  it('handles the first Escape inside the modal without closing an underlying editor', async () => {
    const dialog = renderDialog()
    const choice = showConfirm('Delete?')
    await flushPromises()
    const underlying = vi.fn()
    window.addEventListener('keydown', underlying)
    try {
      await dialog.get('.btn-secondary').trigger('keydown', { key: 'Escape' })
      expect(await choice).toBe(false)
      expect(underlying).not.toHaveBeenCalled()
    } finally {
      window.removeEventListener('keydown', underlying)
    }
  })

  it('keeps Tab and Shift+Tab inside the active dialog', async () => {
    const dialog = renderDialog()
    const choice = showConfirm('Delete?')
    await flushPromises()
    const ok = dialog.get('.btn-primary')
    const message = dialog.get('.dialog-message')
    await ok.trigger('keydown', { key: 'Tab' })
    expect(document.activeElement).toBe(message.element)
    await message.trigger('keydown', { key: 'Tab', shiftKey: true })
    expect(document.activeElement).toBe(ok.element)
    await ok.trigger('click')
    expect(await choice).toBe(true)
  })

  it('shows timing corrections and import success in arrival order and resolves both callers', async () => {
    const dialog = renderDialog()
    const resolved: string[] = []
    const timing = showAlert('Timing corrected').then(() => resolved.push('timing'))
    const loaded = showAlert('Loaded 1 server').then(() => resolved.push('loaded'))
    await flushPromises()
    expect(dialog.get('.dialog-message').text()).toBe('Timing corrected')
    await dialog.get('.btn-primary').trigger('click')
    await timing
    expect(resolved).toEqual(['timing'])
    expect(dialog.get('.dialog-message').text()).toBe('Loaded 1 server')
    const repeat = new KeyboardEvent('keydown', { key: 'Enter', repeat: true, bubbles: true, cancelable: true })
    dialog.get('.btn-primary').element.dispatchEvent(repeat)
    expect(repeat.defaultPrevented).toBe(true)
    expect(state.value.visible).toBe(true)
    await dialog.get('.btn-primary').trigger('click')
    await loaded
    expect(resolved).toEqual(['timing', 'loaded'])
    expect(state.value.visible).toBe(false)
  })

  it('resets consecutive prompts, ignores IME confirmation, and handles each Enter or Escape only once', async () => {
    const first = showPrompt('Open config', 'a.json')
    const second = showPrompt('Open config', 'b.json')
    const third = showConfirm('Delete?')
    const dialog = renderDialog()
    await flushPromises()
    const input = dialog.get('input')
    expect(document.activeElement).toBe(input.element)
    expect(input.element.value).toBe('a.json')
    await input.setValue('new.json')
    await input.trigger('keydown', { key: 'Enter', isComposing: true })
    expect(input.element.value).toBe('new.json')
    await input.trigger('keydown', { key: 'Enter' })
    expect(await first).toBe('new.json')
    await flushPromises()
    expect(dialog.get('input').element.value).toBe('b.json')
    await dialog.get('input').trigger('keydown', { key: 'Escape' })
    expect(await second).toBeNull()
    await flushPromises()
    expect(dialog.get('.dialog-message').text()).toBe('Delete?')
    await dialog.get('.btn-secondary').trigger('click')
    expect(await third).toBe(false)
  })
})

it('sends all six built-in frame templates with a matching APDU length', async () => {
  wrapper = mount(ParseFrameDialog, {
    props: { visible: true },
    global: { stubs: { teleport: true } },
  })
  const templates = wrapper.findAll('.template-btn')
  expect(templates).toHaveLength(6)
  for (const template of templates) {
    await template.trigger('click')
    const [command, args] = vi.mocked(invoke).mock.calls.at(-1)!
    expect(command).toBe('parse_frame_full')
    const bytes = (args as { data: string }).data.split(' ').map(x => Number.parseInt(x, 16))
    expect(bytes[0]).toBe(0x68)
    expect(bytes[1], template.text()).toBe(bytes.length - 2)
  }
})
