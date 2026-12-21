<script setup lang="ts">
// Context: the folders agents may see, from anywhere on disk. Each card has a
// role, an include switch and a read-only switch; psi-core enforces both.
import { ref } from 'vue'
import { useApp } from '../stores/app'
import type { RootView } from '../lib/types'
import Blankslate from '../components/ui/Blankslate.vue'
import Button from '../components/ui/Button.vue'
import Label from '../components/ui/Label.vue'

const app = useApp()
const ROLES = ['Backend', 'Frontend', 'Docs', 'Mobile', 'Infra', 'Shared library']
const removing = ref<RootView | null>(null)
function setRole(r: RootView, role: string) { if (role !== r.role) void app.updateFolder(r.id, { role }) }
function setLabel(r: RootView, label: string) { if (label.trim() && label !== r.label) void app.updateFolder(r.id, { label }) }
async function confirmRemove() { const r = removing.value; removing.value = null; if (r) await app.removeFolder(r.id) }
</script>

<template>
  <div class="ctx scroll">
    <div class="top">
      <div>
        <h1>Context</h1>
        <p class="muted">Agents read and write only inside included folders. <code>.env</code> files and <code>.git</code> are always off limits. The first included folder is where the agent starts.</p>
      </div>
      <Button v-if="app.roots.length" variant="primary" @click="app.addFolder()">＋ Add folder</Button>
    </div>
    <Blankslate v-if="!app.roots.length" icon="▭" title="No folders yet" text="Attach a project folder. You can add more from other drives, for example a backend and a frontend.">
      <Button variant="primary" size="lg" @click="app.addFolder()">＋ Add folder</Button>
    </Blankslate>
    <div v-else class="cards">
      <article v-for="(r, i) in app.roots" :key="r.id" class="card fade" :class="{ off: !r.included }">
        <span class="ic" aria-hidden="true">{{ r.included ? '▣' : '▢' }}</span>
        <div class="info">
          <div class="name">
            <input class="label" :value="r.label" :aria-label="'Name of ' + r.path" @change="setLabel(r, ($event.target as HTMLInputElement).value)" />
            <Label v-if="r.included && app.primary?.id === r.id" tone="done">Starts here</Label>
            <Label :tone="r.tracked ? 'accent' : 'attention'">{{ r.tracked ? 'Git-tracked' : 'Not tracked' }}</Label>
            <Label v-if="r.readOnly" tone="attention">Read-only</Label>
          </div>
          <code class="path">{{ r.path }}</code>
          <div class="ctl">
            <label class="role">Role
              <input :value="r.role" list="psi-roles" placeholder="Backend, Frontend, Docs…" @change="setRole(r, ($event.target as HTMLInputElement).value)" />
            </label>
            <label class="sw"><input type="checkbox" :checked="r.included" @change="app.updateFolder(r.id, { included: !r.included })" /> Include</label>
            <label class="sw"><input type="checkbox" :checked="r.readOnly" @change="app.updateFolder(r.id, { readOnly: !r.readOnly })" /> Read-only</label>
            <span class="grow" />
            <Button v-if="!r.tracked" size="sm" @click="app.track(r.id)">Track changes</Button>
            <Button size="sm" variant="danger" :aria-label="'Remove ' + r.label + ' from the context'" @click="removing = r">Remove</Button>
          </div>
          <p v-if="!r.tracked && i === 0" class="hint dim">Track changes makes every agent edit revertible from Changes.</p>
        </div>
      </article>
    </div>
    <datalist id="psi-roles"><option v-for="x in ROLES" :key="x" :value="x" /></datalist>

    <div v-if="removing" class="confirm" role="alertdialog" aria-label="Remove folder">
      <p>Remove <b>{{ removing.label }}</b> from the context? Agents lose access to it. <b>No files are deleted</b>; you can add it again any time.</p>
      <div><Button @click="removing = null">Cancel</Button><Button variant="danger" @click="confirmRemove">Remove</Button></div>
    </div>
  </div>
</template>

<style scoped>
.ctx { flex: 1; padding: 24px 32px; position: relative; }
.top { display: flex; gap: 16px; align-items: flex-start; justify-content: space-between; margin-bottom: 20px; }
h1 { margin: 0; font-size: 28px; font-weight: 600; }
.top p { margin: 4px 0 0; max-width: 720px; }
.cards { display: grid; gap: 12px; max-width: 960px; }
.card { display: flex; gap: 16px; align-items: flex-start; padding: 16px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); }
.card.off { background: var(--subtle); }
.card.off .label, .card.off .path { color: var(--faint); }
.ic { font-size: 40px; line-height: 40px; width: 40px; text-align: center; color: var(--accent); flex: none; }
.off .ic { color: var(--faint); }
.info { display: grid; gap: 8px; flex: 1; }
.name { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
.label { font-size: 16px; font-weight: 600; border: 1px solid transparent; background: transparent; border-radius: var(--radius); padding: 2px 6px; margin-left: -6px; width: 16ch; }
.label:hover, .label:focus { border-color: var(--border); background: var(--bg); }
.path { font-size: 12.5px; color: var(--muted); overflow-wrap: anywhere; }
.ctl { display: flex; gap: 16px; align-items: center; flex-wrap: wrap; font-size: 13px; }
.role { display: inline-flex; gap: 8px; align-items: center; color: var(--muted); }
.role input { height: 28px; width: 180px; padding: 0 8px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); color: var(--fg); }
.sw { display: inline-flex; gap: 6px; align-items: center; cursor: pointer; }
.grow { flex: 1; }
.hint { margin: 0; font-size: 12px; }
.confirm { position: fixed; left: 50%; bottom: 24px; transform: translateX(-50%); width: min(560px, calc(100% - 32px)); background: var(--bg); border: 1px solid var(--danger); border-radius: var(--radius); box-shadow: var(--shadow); padding: 16px; z-index: 20; }
.confirm p { margin: 0 0 12px; }
.confirm div { display: flex; gap: 8px; justify-content: flex-end; }
</style>
