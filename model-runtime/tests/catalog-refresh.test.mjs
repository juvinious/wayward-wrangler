import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtemp, readFile, rm, writeFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';

test('explicit public refresh adds a model across processes and survives an offline refresh', async () => {
  const root = await mkdtemp(join(tmpdir(), 'waywr-catalog-'));
  try {
    const provider = 'openai-codex';
    const id = 'future-fixture-model';
    const hook = join(root, 'public-feed.mjs');
    await writeFile(hook, `globalThis.fetch = async (url, options) => {
      if (process.env.NETWORK !== 'fixture') throw Error('offline');
      if (new URL(url).hostname !== 'pi.dev' || new URL(url).pathname !== '/api/models/providers/openai-codex') throw Error('unexpected URL');
      if (!options.headers['User-Agent']?.startsWith('pi/') || options.headers.authorization) throw Error('unexpected headers');
      return Response.json([{provider:'openai-codex', api:'openai-codex-responses', id:'future-fixture-model',
        name:'Future fixture', baseUrl:'https://chatgpt.com/backend-api', contextWindow:80000,
        maxTokens:8000, reasoning:true, thinkingLevelMap:{off:null,xhigh:'xhigh'}, input:['text']}]);
    };`);
    function bridge(action, network = 'offline', input = {provider}) {
      return spawnSync(process.execPath, ['--import', hook, resolve('dist/bridge.mjs'), action], {
        env:{PATH:process.env.PATH, HOME:root, NETWORK:network}, input:JSON.stringify(input), encoding:'utf8',
        maxBuffer:2 * 1024 * 1024,
      });
    }
    function lookup() {
      const result = bridge('describe');
      assert.equal(result.status, 0, result.stderr);
      return JSON.parse(result.stdout).models.find(m => m.provider === provider && m.model === id);
    }
    assert.equal(lookup(), undefined);
    const updated = bridge('refresh', 'fixture');
    assert.equal(updated.status, 0, updated.stderr);
    assert.equal(lookup().context_window, 80000);
    assert(lookup().thinking_levels.includes('xhigh'));
    assert.notEqual(bridge('refresh').status, 0);
    assert.equal(lookup().context_window, 80000);

    const cachePath = join(root, '.cache/waywr/catalog-v1/openai-codex.json');
    const cache = JSON.parse(await readFile(cachePath, 'utf8'));
    const frozen = {sdk:cache.sdk, model:cache.models[id]};
    await rm(cachePath);
    assert.equal(lookup(), undefined);
    const packet = {provider, model:id, execution:{runtime:{catalog_model:frozen}, options:{reasoning:'off'}}};
    const attempt = bridge('run', 'offline', {packet,directory:root});
    const outcome = JSON.parse(attempt.stdout);
    assert.equal(outcome.request_sent,false);
    assert.match(outcome.reason,/unsupported for this model/);
  } finally { await rm(root, {recursive:true, force:true}); }
});
