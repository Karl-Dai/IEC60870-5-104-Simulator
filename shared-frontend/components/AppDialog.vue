<script setup lang="ts">
import { ref, watch, nextTick } from 'vue'
import { useDialogState } from '../composables/useDialog'
import { useI18n } from '../i18n'
import AppButton from './ui/AppButton.vue'
import AppInput from './ui/AppInput.vue'

const { state, dialogConfirm, dialogCancel } = useDialogState()
const { t } = useI18n()
const dialogRef = ref<HTMLElement | null>(null)
const inputRef = ref<InstanceType<typeof AppInput> | null>(null)
const inputValue = ref('')
let opener: HTMLElement | null = null

// Queued dialogs can replace one another without a change to visible.
watch(state, async (dialog, previous) => {
  if (!dialog.visible) {
    opener?.focus()
    opener = null
    return
  }
  if (!previous?.visible && document.activeElement instanceof HTMLElement) {
    opener = document.activeElement
  }
  inputValue.value = dialog.defaultValue
  await nextTick()
  if (state.value !== dialog) return
  if (dialog.mode === 'prompt') {
    inputRef.value?.focus()
    inputRef.value?.select()
  } else {
    // Default to Cancel on a confirmation, OK on an informational alert.
    dialogRef.value?.querySelector('button')?.focus()
  }
}, { immediate: true })

function handleConfirm() {
  if (state.value.mode === 'prompt') {
    dialogConfirm(inputValue.value)
  } else {
    dialogConfirm()
  }
}

function handleKeydown(e: KeyboardEvent) {
  if (e.isComposing) return
  // A held key must not dismiss the next dialog as focus moves to it.
  if (e.repeat && (e.key === 'Enter' || e.key === 'Escape')) {
    e.preventDefault()
    e.stopPropagation()
    return
  }
  if (e.key === 'Escape') {
    e.preventDefault()
    e.stopPropagation()
    dialogCancel()
  } else if (e.key === 'Enter' && e.target instanceof HTMLInputElement) {
    // Buttons must keep their native activation, including Enter on Cancel.
    e.preventDefault()
    handleConfirm()
  } else if (e.key === 'Tab') {
    const items = dialogRef.value?.querySelectorAll<HTMLElement>('[tabindex="0"], input, button')
    if (!items?.length) return
    const start = items.item(e.shiftKey ? items.length - 1 : 0)
    const end = items.item(e.shiftKey ? 0 : items.length - 1)
    if (e.target === end) {
      e.preventDefault()
      start.focus()
    }
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="dialog-pop">
    <div v-if="state.visible" class="dialog-backdrop dialog-blur" @mousedown.self="dialogCancel" @keydown="handleKeydown">
      <div ref="dialogRef" class="dialog" :class="{ 'dialog--alert': state.mode === 'alert' }" role="dialog" aria-modal="true" :aria-label="state.title">
        <div class="dialog-header">
          <span class="dialog-title">{{ state.title }}</span>
        </div>
        <div class="dialog-body">
          <p :key="state.message" class="dialog-message" data-testid="app-dialog-message" tabindex="0">{{ state.message }}</p>
          <AppInput
            v-if="state.mode === 'prompt'"
            ref="inputRef"
            v-model="inputValue"
            class="dialog-input"
          />
        </div>
        <div class="dialog-footer">
          <AppButton
            v-if="state.mode !== 'alert'"
            variant="secondary"
            class="btn btn-secondary"
            @click="dialogCancel"
          >{{ t('appDialog.cancel') }}</AppButton>
          <AppButton
            variant="primary"
            class="btn btn-primary"
            @click="handleConfirm"
          >{{ t('appDialog.ok') }}</AppButton>
        </div>
      </div>
    </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.dialog-backdrop {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: var(--z-dialog);
}

.dialog {
  background: var(--bg-app);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-lg);
  width: 360px;
  max-width: 90vw;
  max-height: 90vh;
  display: flex;
  flex-direction: column;
  box-shadow: var(--shadow-lg);
}

.dialog--alert {
  width: 520px;
}

.dialog-header {
  padding: var(--space-4) var(--space-5) 0;
}

.dialog-title {
  font-size: var(--text-lg);
  font-weight: 600;
  color: var(--text-primary);
}

.dialog-body {
  padding: var(--space-3) var(--space-5) var(--space-4);
  min-height: 0;
}

.dialog-message {
  font-size: var(--text-md);
  color: var(--text-secondary);
  line-height: 1.5;
  margin: 0 0 var(--space-2);
  max-height: min(60vh, 480px);
  overflow-y: auto;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}

.dialog-input {
  margin-top: var(--space-1);
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
  padding: 0 var(--space-5) var(--space-4);
}
</style>
