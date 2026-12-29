<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import Field from './ui/Field.svelte'
  import Modal from './ui/Modal.svelte'
  import { ago, decode, encode, staff, when, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  type Passkey = { id: string; name: string; created_at: string; last_used_at: string | null }
  const path = staff + 'passkeys'
  const supported = 'PublicKeyCredential' in window
  let list = $state<Passkey[]>(), naming = $state(false), name = $state('')
  const load = async () => { list = await tools.api(path) }

  function guess() {
    const agent = navigator.userAgent
    return /iPhone|iPad/.test(agent) ? 'iPhone' : /Android/.test(agent) ? 'Android' : /Windows/.test(agent) ? 'Komputer Windows' : /Mac/.test(agent) ? 'Mac' : 'Komputer'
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
        throw Error(reason === 'InvalidStateError' ? 'Perangkat ini sudah punya passkey untuk ZokuPanel.' : reason === 'NotAllowedError' ? 'Pembuatan passkey dibatalkan.' : 'Perangkat ini tidak bisa membuat passkey.')
      }
      const answer = made.response as AuthenticatorAttestationResponse
      await tools.api(path, 'POST', { name: label, credential: {
        id: made.id, rawId: encode(made.rawId), type: made.type,
        response: { attestationObject: encode(answer.attestationObject), clientDataJSON: encode(answer.clientDataJSON), transports: answer.getTransports?.() ?? [] },
      } })
      await load()
      tools.notify('Passkey ' + label + ' siap dipakai untuk masuk.')
    })
  }
  async function remove(item: Passkey) {
    const reason = await tools.ask({ title: 'Hapus passkey ' + item.name + '?', text: 'Perangkat itu tidak bisa masuk lagi tanpa kata sandi. Hapus juga dari pengelola passkey di perangkatnya.', confirm: 'Hapus passkey', danger: true, reason: 'Menghapus passkey' })
    if (reason === null) return
    void tools.run(async () => { await tools.api(path + '/' + item.id, 'DELETE'); await load(); tools.notify('Passkey dihapus.') })
  }
  onMount(() => tools.refresh(load))
</script>

<section class="flush">
  <header><div><h2>Passkey</h2><p class="muted">Masuk dengan sidik jari, wajah, atau PIN perangkat. Menggantikan kata sandi dan kode autentikator sekaligus.</p></div>
    {#if supported}<button class="primary" disabled={busy} onclick={() => { name = guess(); naming = true }}><Icon name="plus" size={16} />Tambah passkey</button>{/if}</header>
  {#if list}
    <table>
      <thead><tr><th>Perangkat</th><th>Ditambahkan</th><th>Terakhir dipakai</th><th><span class="sr-only">Tindakan</span></th></tr></thead>
      <tbody>
        {#each list as item (item.id)}
          <tr><th scope="row"><span class="with-icon"><Icon name="finger" size={18} />{item.name}</span></th><td class="muted">{when(item.created_at)}</td><td class="muted">{item.last_used_at ? ago(item.last_used_at) : 'Belum pernah'}</td>
            <td class="act"><button disabled={busy} onclick={() => remove(item)}>Hapus</button></td></tr>
        {:else}<tr><td colspan="4" class="muted">{supported ? 'Belum ada passkey. Tambahkan satu untuk tiap perangkat yang Anda pakai.' : 'Browser ini tidak mendukung passkey.'}</td></tr>{/each}
      </tbody>
    </table>
  {/if}
</section>
<section>
  <h2>Kata sandi dan autentikator</h2>
  <p>Keduanya tetap berlaku sebagai cadangan kalau perangkat ber-passkey hilang. Mengganti kata sandi atau autentikator dilakukan dari halaman <a href="#akun">Akun admin</a>, atau dari zokuManage di server.</p>
</section>
{#if naming}
  <Modal title="Tambah passkey" close={() => naming = false}>
    <form novalidate onsubmit={event => { event.preventDefault(); add() }}>
      <Field label="Nama perangkat" bind:value={name} max={60} autofocus hint="Supaya mudah dikenali saat perangkatnya hilang." />
      <div class="actions end"><button type="button" onclick={() => naming = false}>Batal</button><button class="primary" disabled={!name.trim()}>Lanjutkan</button></div>
    </form>
  </Modal>
{/if}
