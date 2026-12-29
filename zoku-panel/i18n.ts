/**
 * Bahasa Panel. Bawaannya Inggris. Pilihan disimpan di cookie yang juga dibaca halaman masuk
 * dan API, jadi pesan dari server memakai bahasa yang sama.
 */
export type Lang = 'en' | 'id'
export const lang: Lang = /(?:^|;\s*)zoku_lang=id(?:;|$)/.test(document.cookie) ? 'id' : 'en'
/** Format tanggal dan angka. */
export const locale = lang === 'id' ? 'id-ID' : 'en-GB'
export const t = (english: string, indonesian: string) => lang === 'id' ? indonesian : english
/** Halaman dimuat ulang supaya teks dari server ikut berganti. */
export function choose(next: Lang) {
  document.cookie = 'zoku_lang=' + next + '; path=/; max-age=31536000; samesite=lax' + (location.protocol === 'https:' ? '; secure' : '')
  location.reload()
}
document.documentElement.lang = lang
