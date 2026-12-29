const id = document.documentElement.lang === 'id';
const t = (english, indonesian) => id ? indonesian : english;

for (const toggle of document.querySelectorAll('.password-toggle')) {
  const field = document.getElementById(toggle.getAttribute('aria-controls'));
  if (!(field instanceof HTMLInputElement) || field.type !== 'password') continue;

  toggle.addEventListener('click', () => {
    const visible = field.type === 'password';
    field.type = visible ? 'text' : 'password';
    toggle.setAttribute('aria-pressed', String(visible));
  });

  if (id) toggle.setAttribute('aria-label', 'Tampilkan kata sandi');
  toggle.hidden = false;
}

const passkey = document.querySelector('.passkey');
if (passkey && window.PublicKeyCredential) {
  const button = document.getElementById('passkey-login');
  const status = document.getElementById('passkey-status');
  const decode = text => Uint8Array.from(atob(text.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
  const encode = buffer => btoa(String.fromCharCode(...new Uint8Array(buffer))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  const say = (text, bad) => { status.textContent = text; status.classList.toggle('problem', bad); };
  const send = async (path, body) => {
    const response = await fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body ?? {}), cache: 'no-store' });
    const result = await response.json().catch(() => null);
    if (!response.ok) {
      throw Error({
        passkey_rejected: t('This passkey isn\'t registered to a ZokuPanel admin. Sign in with your password, then add it in the Security menu.', 'Passkey ini tidak terdaftar untuk admin ZokuPanel. Masuk dengan kata sandi, lalu daftarkan di menu Keamanan.'),
        passkey_expired: t('Time ran out. Press the button again.', 'Waktunya habis. Tekan tombolnya sekali lagi.'),
      }[result?.code] ?? (response.status === 429 ? t('Too many attempts. Wait a few minutes.', 'Terlalu banyak percobaan. Tunggu beberapa menit.') : t('The server couldn\'t process the passkey. Try again.', 'Server belum bisa memproses passkey. Coba lagi.')));
    }
    return result.data;
  };

  button.addEventListener('click', async () => {
    button.disabled = true;
    say(t('Follow the prompts on your device.', 'Ikuti petunjuk di perangkat Anda.'), false);
    try {
      const { publicKey } = await send('/auth/passkey/options');
      publicKey.challenge = decode(publicKey.challenge);
      delete publicKey.allowCredentials;
      const credential = await navigator.credentials.get({ publicKey });
      const { authenticatorData, clientDataJSON, signature, userHandle } = credential.response;
      const { location: next } = await send('/auth/passkey', {
        id: credential.id, rawId: encode(credential.rawId), type: credential.type,
        response: { authenticatorData: encode(authenticatorData), clientDataJSON: encode(clientDataJSON), signature: encode(signature), userHandle: userHandle && encode(userHandle) },
      });
      say(t('Done. Opening ZokuPanel…', 'Berhasil. Membuka ZokuPanel…'), false);
      location.assign(next);
    } catch (error) {
      say(error.name === 'NotAllowedError' ? t('Cancelled, or this device has no passkey for ZokuPanel.', 'Dibatalkan, atau perangkat ini belum punya passkey untuk ZokuPanel.') : error.message, true);
      button.disabled = false;
    }
  });
  passkey.hidden = false;
}
