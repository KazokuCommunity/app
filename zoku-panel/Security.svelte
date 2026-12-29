<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import Field from './ui/Field.svelte'
  import Modal from './ui/Modal.svelte'
  import { ago, decode, encode, staff, when, type Tools } from './shared'
  import { t } from './i18n'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  type Passkey = { id: string; name: string; created_at: string; last_used_at: string | null }
  const path = staff + 'passkeys'
  const supported = 'PublicKeyCredential' in window
  let list = $state<Passkey[]>(), naming = $state(false), name = $state('')
  const load = async () => { list = await tools.api(path) }

  function guess() {
    const agent = navigator.userAgent
    return /iPhone|iPad/.test(agent) ? 'iPhone' : /Android/.test(agent) ? 'Android' : /Windows/.test(agent) ? t('Windows computer', 'Komputer Windows') : /Mac/.test(agent) ? 'Mac' : t('Computer', 'Komputer')
  }
  function add() {
    const label = name.trim()
    if (!label) return
    naming = false
    void tools.run(async () => {
      const { publicKey } = await tools.api(path + '/options', 'POST', {})
      const options: PublicKeyCredentialCreationOptions = {
        ...publicKey, challenge: decode(publicKey.challenge), user: { ...publicKey.user, id: decode(publicKey.user.id) },
        excludeCredentials: (publicKey.excludeCredentials ?? []).map((item: { id: string }) => ({ ...item, id: decode(item.id) })),
      }
      let made: PublicKeyCredential
      try { made = await navigator.credentials.create({ publicKey: options }) as PublicKeyCredential }
      catch (error) {
        const reason = (error as Error).name
        throw Error(reason === 'InvalidStateError' ? t('This device already has a passkey for ZokuPanel.', 'Perangkat ini sudah punya passkey untuk ZokuPanel.') : reason === 'NotAllowedError' ? t('Passkey creation was cancelled.', 'Pembuatan passkey dibatalkan.') : t("This device can't create a passkey.", 'Perangkat ini tidak bisa membuat passkey.'))
      }
      const answer = made.response as AuthenticatorAttestationResponse
      await tools.api(path, 'POST', { name: label, credential: {
        id: made.id, rawId: encode(made.rawId), type: made.type,
        response: { attestationObject: encode(answer.attestationObject), clientDataJSON: encode(answer.clientDataJSON), transports: answer.getTransports?.() ?? [] },
      } })
      await load()
      tools.notify('Passkey ' + label + t(' is ready for signing in.', ' siap dipakai untuk masuk.'))
    })
  }
  async function remove(item: Passkey) {
    const reason = await tools.ask({ title: t('Remove passkey ', 'Hapus passkey ') + item.name + '?', text: t("That device can't sign in without a password anymore. Remove the passkey from the device's passkey manager too.", 'Perangkat itu tidak bisa masuk lagi tanpa kata sandi. Hapus juga dari pengelola passkey di perangkatnya.'), confirm: t('Remove passkey', 'Hapus passkey'), danger: true, reason: t('Removing a passkey', 'Menghapus passkey') })
    if (reason === null) return
    void tools.run(async () => { await tools.api(path + '/' + item.id, 'DELETE'); await load(); tools.notify(t('Passkey removed.', 'Passkey dihapus.')) })
  }
  onMount(() => tools.refresh(load))
</script>

<section class="flush">
  <header><div><h2>Passkey</h2><p class="muted">{t('Sign in with a fingerprint, face, or device PIN. Replaces both the password and the authenticator code.', 'Masuk dengan sidik jari, wajah, atau PIN perangkat. Menggantikan kata sandi dan kode autentikator sekaligus.')}</p></div>
    {#if supported}<button class="primary" disabled={busy} onclick={() => { name = guess(); naming = true }}><Icon name="plus" size={16} />{t('Add passkey', 'Tambah passkey')}</button>{/if}</header>
  {#if list}
    <table>
      <thead><tr><th>{t('Device', 'Perangkat')}</th><th>{t('Added', 'Ditambahkan')}</th><th>{t('Last used', 'Terakhir dipakai')}</th><th><span class="sr-only">{t('Action', 'Tindakan')}</span></th></tr></thead>
      <tbody>
        {#each list as item (item.id)}
          <tr><th scope="row"><span class="with-icon"><Icon name="finger" size={18} />{item.name}</span></th><td class="muted">{when(item.created_at)}</td><td class="muted">{item.last_used_at ? ago(item.last_used_at) : t('Never', 'Belum pernah')}</td>
            <td class="act"><button disabled={busy} onclick={() => remove(item)}>{t('Remove', 'Hapus')}</button></td></tr>
        {:else}<tr><td colspan="4" class="muted">{supported ? t('No passkeys yet. Add one for each device you use.', 'Belum ada passkey. Tambahkan satu untuk tiap perangkat yang Anda pakai.') : t("This browser doesn't support passkeys.", 'Browser ini tidak mendukung passkey.')}</td></tr>{/each}
      </tbody>
    </table>
  {/if}
</section>
<section>
  <h2>{t('Password and authenticator', 'Kata sandi dan autentikator')}</h2>
  <p>{t('Both keep working as a backup if you lose a device with a passkey. Change the password or authenticator on the', 'Keduanya tetap berlaku sebagai cadangan kalau perangkat ber-passkey hilang. Mengganti kata sandi atau autentikator dilakukan dari halaman')} <a href="#akun">{t('Admin accounts', 'Akun admin')}</a>{t(' page, or with zokuManage on the server.', ', atau dari zokuManage di server.')}</p>
</section>
{#if naming}
  <Modal title={t('Add passkey', 'Tambah passkey')} close={() => naming = false}>
    <form novalidate onsubmit={event => { event.preventDefault(); add() }}>
      <Field label={t('Device name', 'Nama perangkat')} bind:value={name} max={60} autofocus hint={t('So you can recognize it if the device is lost.', 'Supaya mudah dikenali saat perangkatnya hilang.')} />
      <div class="actions end"><button type="button" onclick={() => naming = false}>{t('Cancel', 'Batal')}</button><button class="primary" disabled={!name.trim()}>{t('Continue', 'Lanjutkan')}</button></div>
    </form>
  </Modal>
{/if}
