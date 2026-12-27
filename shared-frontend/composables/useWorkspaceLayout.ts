import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

export const TREE_MIN = 180
export const PANEL_MIN = 220
export const LOG_MIN = 80
const TREE_MAX = 480
const PANEL_MAX = 600
const TABLE_MIN = 320
const SPLITTER_WIDTH = 4

function savedSize(key: string, fallback: number, min: number, max: number) {
  const size = ref(fallback)
  try {
    const value = Number(localStorage.getItem(key))
    if (Number.isInteger(value) && value >= min && value <= max) size.value = value
  } catch { /* storage unavailable */ }
  watch(size, value => {
    try { localStorage.setItem(key, String(Math.round(value))) } catch { /* storage unavailable */ }
  })
  return size
}

export function useWorkspaceLayout(app: 'master' | 'slave') {
  const prefix = app === 'master' ? 'iec104master.layout' : 'iec104.layout'
  const tree = savedSize(prefix + '.treeWidth', 240, TREE_MIN, TREE_MAX)
  const panel = savedSize(prefix + '.panelWidth', 280, PANEL_MIN, PANEL_MAX)
  const logKey = app === 'master' ? 'iec104.logPanel.height' : 'iec104.layout.logHeight'
  const log = savedSize(logKey, app === 'master' ? 220 : 200, LOG_MIN, 100000)
  const width = ref(window.innerWidth)
  const height = ref(window.innerHeight)
  function resize() {
    width.value = window.innerWidth
    height.value = window.innerHeight
  }
  onMounted(() => window.addEventListener('resize', resize))
  onBeforeUnmount(() => window.removeEventListener('resize', resize))

  // Only an explicit drag changes the saved sizes. A temporary narrow window
  // must not discard the user's layout for a larger screen.
  const sideSpace = computed(() => Math.max(TREE_MIN + PANEL_MIN, width.value - TABLE_MIN - 2 * SPLITTER_WIDTH))
  const fittedTree = computed(() => {
    const extra = sideSpace.value - TREE_MIN - PANEL_MIN
    const wanted = tree.value - TREE_MIN + panel.value - PANEL_MIN
    return wanted <= extra ? tree.value : TREE_MIN + Math.round(extra * (tree.value - TREE_MIN) / wanted)
  })
  const fittedPanel = computed(() => Math.min(panel.value, sideSpace.value - fittedTree.value))
  const treeMax = computed(() => Math.min(TREE_MAX, sideSpace.value - fittedPanel.value))
  const panelMax = computed(() => Math.min(PANEL_MAX, sideSpace.value - fittedTree.value))
  const logMax = computed(() => Math.max(LOG_MIN, Math.floor(height.value * 0.7)))
  const treeWidth = computed({
    get: () => fittedTree.value,
    set(value: number) {
      panel.value = fittedPanel.value
      tree.value = value
    },
  })
  const panelWidth = computed({
    get: () => fittedPanel.value,
    set(value: number) {
      tree.value = fittedTree.value
      panel.value = value
    },
  })
  const logHeight = computed({
    get: () => Math.min(logMax.value, log.value),
    set(value: number) { log.value = value },
  })
  return { treeWidth, panelWidth, logHeight, treeMax, panelMax, logMax }
}
