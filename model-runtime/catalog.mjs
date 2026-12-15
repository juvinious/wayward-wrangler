// Read only public chat-model metadata. Endpoints, auth and adapters come from
// the installed provider or the user's explicit provider configuration.
import {PI_AI_VERSION} from '@earendil-works/pi-ai';
import {mkdir, readFile, rename, rm, writeFile} from 'node:fs/promises';
import {join} from 'node:path';
import {randomUUID} from 'node:crypto';

const maxBytes = 4 * 1024 * 1024;
function cacheDir() {
  return join(process.env.XDG_CACHE_HOME || join(process.env.HOME, '.cache'), 'waywr', 'catalog-v1');
}
function shortText(value, limit) {
  return typeof value === 'string' && value.length > 0 && value.length <= limit && !/[\x00-\x1f\x7f]/u.test(value);
}
function catalogRow(model) {
  if (!model || (model.type && model.type !== 'chat') || !shortText(model.id, 256) ||
      !shortText(model.api, 100) || !shortText(model.baseUrl, 2000) ||
      !Number.isSafeInteger(model.contextWindow) || model.contextWindow <= 0 ||
      !Number.isSafeInteger(model.maxTokens) || model.maxTokens <= 0 || typeof model.reasoning !== 'boolean') return;
  const levels = Object.fromEntries(Object.entries(model.thinkingLevelMap || {}).filter(
    ([key,value]) => /^[a-z]{1,16}$/.test(key) && (value === null || shortText(value, 32))));
  const row = {id:model.id, name:shortText(model.name, 256) ? model.name : model.id,
    api:model.api, baseUrl:model.baseUrl, contextWindow:model.contextWindow, maxTokens:model.maxTokens,
    input:Array.isArray(model.input) ? model.input.filter(v => v === 'text' || v === 'image') : ['text'],
    reasoning:model.reasoning, thinkingLevelMap:levels};
  if (['input','output','cacheRead','cacheWrite'].every(k => Number.isFinite(model.cost?.[k]) && model.cost[k] >= 0)) {
    const rates = ['input','output','cacheRead','cacheWrite'];
    row.cost = Object.fromEntries(rates.map(k => [k,model.cost[k]]));
    if (Array.isArray(model.cost.tiers)) {
      const keys = ['inputTokensAbove', ...rates];
      row.cost.tiers = model.cost.tiers.filter(t => keys.every(k => Number.isFinite(t?.[k]) && t[k] >= 0))
        .map(t => Object.fromEntries(keys.map(k => [k,t[k]])));
    }
  }
  return row;
}

export function resolvedModel(provider, record) {
  const row = catalogRow(record);
  if (!row || !provider) return;
  const models = provider.getModels();
  const match = m => m.api === row.api && m.baseUrl === row.baseUrl;
  const template = models.find(m => m.id === row.id) ?? models.find(match);
  if (template && match(template)) return {...template, ...row};
}

export async function refreshCatalog(provider) {
  if (!provider || !/^[a-zA-Z0-9_-]+$/.test(provider.id)) throw Error('Choose a bundled provider to refresh');
  const response = await fetch('https://pi.dev/api/models/providers/' + encodeURIComponent(provider.id), {
    headers:{Accept:'application/json', 'User-Agent':'pi/' + PI_AI_VERSION}, credentials:'omit',
    redirect:'error', signal:AbortSignal.timeout(5000),
  });
  if (!response.ok) throw Error('Public catalog returned HTTP ' + response.status);
  const chunks = [];
  let size = 0;
  for await (const chunk of response.body) {
    size += chunk.length;
    if (size > maxBytes) throw Error('Catalog exceeds size limit');
    chunks.push(chunk);
  }
  const data = JSON.parse(Buffer.concat(chunks).toString('utf8'));
  const entries = Array.isArray(data) ? data : data?.models ?? Object.values(data);
  const rows = new Map();
  for (const model of entries) {
    if (model?.provider && model.provider !== provider.id) continue;
    const row = catalogRow(model);
    if (row && resolvedModel(provider, row)) rows.set(row.id, row);
  }
  if (!rows.size) throw Error('No compatible chat models in public catalog');
  const directory = cacheDir();
  await mkdir(directory, {recursive:true, mode:0o700});
  const dest = join(directory, provider.id + '.json');
  const temp = dest + '.' + randomUUID() + '.tmp';
  try {
    await writeFile(temp, JSON.stringify({sdk:PI_AI_VERSION, models:Object.fromEntries(rows)}), {flag:'wx', mode:0o600});
    await rename(temp, dest);
  } finally { await rm(temp, {force:true}); }
  return rows.size;
}

export async function cachedModels(provider) {
  if (!/^[a-zA-Z0-9_-]+$/.test(provider.id)) return [];
  try {
    const data = JSON.parse(await readFile(join(cacheDir(), provider.id + '.json'), 'utf8'));
    if (data.sdk !== PI_AI_VERSION) return [];
    return Object.values(data.models).map(row => resolvedModel(provider, row)).filter(Boolean);
  } catch { return []; }
}
