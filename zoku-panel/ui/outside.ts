import type { Attachment } from 'svelte/attachments'

/** Memanggil `close` saat pengguna menekan di luar elemen. */
export const outside = (close: () => void): Attachment => node => {
  const press = (event: PointerEvent) => { if (!node.contains(event.target as Node)) close() }
  document.addEventListener('pointerdown', press, true)
  return () => document.removeEventListener('pointerdown', press, true)
}
