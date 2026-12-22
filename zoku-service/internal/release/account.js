for (const toggle of document.querySelectorAll('.password-toggle')) {
  const field = document.getElementById(toggle.getAttribute('aria-controls'));
  if (!(field instanceof HTMLInputElement) || field.type !== 'password') continue;

  toggle.addEventListener('click', () => {
    const visible = field.type === 'password';
    field.type = visible ? 'text' : 'password';
    toggle.setAttribute('aria-pressed', String(visible));
  });

  toggle.hidden = false;
}
