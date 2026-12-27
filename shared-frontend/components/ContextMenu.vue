<script setup lang="ts">
import { onBeforeUnmount, onMounted, onUpdated, ref } from 'vue'

const props = defineProps<{ x: number; y: number }>()
const emit = defineEmits<{ close: [] }>()
const menu = ref<HTMLElement | null>(null)

function position() {
  if (!menu.value) return
  const { width, height } = menu.value.getBoundingClientRect()
  menu.value.style.left = `${Math.max(8, Math.min(props.x, window.innerWidth - width - 8))}px`
  menu.value.style.top = `${Math.max(8, Math.min(props.y, window.innerHeight - height - 8))}px`
}

function close() { emit('close') }
function outside(event: Event) {
  if (!menu.value?.contains(event.target as Node)) close()
}
function keydown(event: KeyboardEvent) {
  if (event.key === 'Escape') close()
}

onMounted(() => {
  position()
  document.addEventListener('pointerdown', outside, true)
  document.addEventListener('click', outside, true)
  document.addEventListener('scroll', outside, true)
  document.addEventListener('keydown', keydown, true)
  window.addEventListener('blur', close)
  window.addEventListener('resize', position)
})
onUpdated(position)
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', outside, true)
  document.removeEventListener('click', outside, true)
  document.removeEventListener('scroll', outside, true)
  document.removeEventListener('keydown', keydown, true)
  window.removeEventListener('blur', close)
  window.removeEventListener('resize', position)
})
</script>

<template>
  <div ref="menu" class="context-menu" @click.stop><slot /></div>
</template>

<style scoped>
.context-menu {
  position: fixed;
  width: max-content;
  max-width: calc(100vw - 16px);
  max-height: calc(100vh - 16px);
  overflow: auto;
}
</style>
