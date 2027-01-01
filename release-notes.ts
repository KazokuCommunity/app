export function releaseNotes(markdown: string, kind: 'server' | 'launcher') {
  return markdown.replace(/\r/g, '').split(/(?=^## )/m).filter(section =>
    /^## (server|launcher)-v\d+\.\d+\.\d+[ \t]/.exec(section)?.[1] === kind,
  ).join('\n')
}

/** Render the subset of Markdown used by the project's checked-in notes and policies. */
export function renderNotes(markdown: string) {
  const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;')
  const inline = (text: string) => text.split(/(`[^`\n]+`)/g).map((part, index) =>
    index % 2 === 1
      ? '<code>' + escape(part.slice(1, -1)) + '</code>'
      : escape(part)
        .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
        .replace(/\[(.+?)\]\((https:\/\/[^)\s]+)\)/g, '<a href="$2" rel="noopener">$1</a>'),
  ).join('')
  if (!markdown.trim()) return ''
  return markdown.replace(/\r/g, '').trim().split(/\n{2,}/).map(block => {
    const heading = /^(#{1,2}) (.+)$/.exec(block)
    if (heading) return `<h${heading[1].length}>${inline(heading[2])}</h${heading[1].length}>`
    if (block.startsWith('- ')) return `<ul>${block.split('\n').map(line => `<li>${inline(line.slice(2))}</li>`).join('')}</ul>`
    return `<p>${inline(block)}</p>`
  }).join('\n')
}
