/** Fades the static splash (index.html) away once the first real screen has painted. */
export function splashDone() {
  const el = document.getElementById('splash')
  if (!el || el.classList.contains('done')) return
  requestAnimationFrame(() => {
    el.classList.add('done')
    setTimeout(() => el.remove(), 220)
  })
}
