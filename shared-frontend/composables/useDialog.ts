import { ref, readonly } from 'vue'
import { useI18n } from '../i18n'
import { localizeLegacyBackendText } from '../i18n/backendText'

const { t, locale } = useI18n()

export type DialogMode = 'alert' | 'confirm' | 'prompt'

export interface DialogState {
  visible: boolean
  mode: DialogMode
  title: string
  message: string
  defaultValue: string
  inputValue: string
}

const state = ref<DialogState>({
  visible: false,
  mode: 'alert',
  title: '',
  message: '',
  defaultValue: '',
  inputValue: '',
})

type DialogResult = string | boolean | null | void
// Importing a config can trigger a timing warning and a completion notice
// before the user dismisses either. Keep the resolver with its own dialog.
const requests: { dialog: DialogState; resolve: (result: DialogResult) => void }[] = []

function open(mode: DialogMode, message: string, defaultValue = ''): Promise<DialogResult> {
  const localizedMessage = localizeLegacyBackendText(
    message,
    locale.value,
    t,
    'appDialog.backendMessageFallback',
  )
  return new Promise((resolve) => {
    const dialog = {
      visible: true,
      mode,
      title: mode === 'alert' ? t('appDialog.titleAlert') : mode === 'confirm' ? t('appDialog.titleConfirm') : t('appDialog.titlePrompt'),
      message: localizedMessage,
      defaultValue,
      inputValue: defaultValue,
    }
    requests.push({ dialog, resolve })
    if (requests.length === 1) state.value = dialog
  })
}

export function showAlert(message: string): Promise<void> {
  return open('alert', message) as Promise<void>
}

export function showConfirm(message: string): Promise<boolean> {
  return open('confirm', message) as Promise<boolean>
}

export function showPrompt(message: string, defaultValue = ''): Promise<string | null> {
  return open('prompt', message, defaultValue) as Promise<string | null>
}

function finish(result: DialogResult) {
  const current = requests.shift()
  if (!current) return
  state.value = requests[0]?.dialog ?? { ...current.dialog, visible: false }
  current.resolve(result)
}

export function dialogConfirm(value?: string) {
  const { mode, inputValue } = state.value
  finish(mode === 'alert' ? undefined : mode === 'confirm' ? true : value ?? inputValue)
}

export function dialogCancel() {
  const mode = state.value.mode
  finish(mode === 'alert' ? undefined : mode === 'confirm' ? false : null)
}

export function useDialogState() {
  return { state: readonly(state), dialogConfirm, dialogCancel }
}

export const dialogKey = Symbol('dialog') as symbol
