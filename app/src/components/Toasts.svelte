<script module lang="ts">
  export interface Toast {
    id: number
    kind: 'error' | 'warning' | 'info'
    message: string
  }
</script>

<script lang="ts">
  import { ToastStack } from '../lib/craft'

  let { toasts, ondismiss }: { toasts: Toast[]; ondismiss: (id: number) => void } = $props()
</script>

<ToastStack {toasts} {ondismiss} />
