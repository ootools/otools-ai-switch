import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const sdkPath = path.join(root, 'native/src/services/builtin_plugins/sdk.js');
const guideNames = [
  'README.md',
  'quickstart.md',
  'provider-api.md',
  'package-format.md',
  'hooks-and-stages.md',
  'host-api.md',
  'middleware-api.md',
  'troubleshooting.md',
];
const guideFiles = guideNames.map((name) => path.join(root, 'docs/plugins', name));
const exampleIds = [
  'account-health',
  'request-header',
  'response-transform',
  'retry-on-custom-error',
];
const allowedHooks = new Set([
  'policy', 'onRequest', 'onRequestHeaders', 'onResponse', 'onResponseHeaders',
  'onStreamEvent', 'onFailure', 'onComplete',
]);
const allowedCapabilities = new Set([
  'request.transform', 'response.transform', 'stream.transform', 'policy.configure',
  'retry.request', 'stream.continue', 'account.read', 'account.write', 'state.read',
  'state.write', 'codec.brotli', 'network.image', 'diagnostics.log',
]);
const requiredCapability = {
  onRequest: 'request.transform',
  onRequestHeaders: 'request.transform',
  onResponse: 'response.transform',
  onResponseHeaders: 'response.transform',
  onStreamEvent: 'stream.transform',
  policy: 'policy.configure',
};

function resolveHook(id, hook, event, contextOptions = {}) {
  const base = path.join(root, 'examples/middleware', id);
  const manifest = JSON.parse(fs.readFileSync(path.join(base, 'plugin.json'), 'utf8'));
  const descriptor = manifest.contributes.middleware.descriptor;
  const seen = { rules: null, event: null };
  const context = vm.createContext({
    __host: {
      compressBrotli: () => 'null',
      fetchAsDataUrl: () => null,
      log: () => {},
      matchRules: (rules, observed) => {
        seen.rules = JSON.parse(rules);
        seen.event = JSON.parse(observed);
        const decision = id === 'retry-on-custom-error'
          ? { action: 'retry', class: 'capacity', rule_id: 'temporary-overload', rule_name: '临时繁忙' }
          : { action: 'record', class: 'semantic', rule_id: 'example-failure', rule_name: '示例失败' };
        return JSON.stringify(decision);
      },
    },
  });
  vm.runInContext(fs.readFileSync(sdkPath, 'utf8'), context, { filename: 'sdk.js' });
  vm.runInContext(fs.readFileSync(path.join(base, 'middleware.js'), 'utf8'), context, { filename: `${id}/middleware.js` });
  const result = context[hook](event, { config: descriptor.defaults || {}, ...contextOptions });
  return { result: JSON.parse(JSON.stringify(result ?? null)), descriptor, seen };
}

test('plugin guide index links to every local guide and example', () => {
  for (const file of guideFiles) assert.ok(fs.existsSync(file), `missing guide: ${path.relative(root, file)}`);
  const markdownFiles = [
    ...guideFiles,
    path.join(root, 'examples/middleware/README.md'),
    ...exampleIds.map((id) => path.join(root, 'examples/middleware', id, 'README.md')),
  ];
  for (const file of markdownFiles) {
    assert.ok(fs.existsSync(file), `missing Markdown file: ${path.relative(root, file)}`);
    const text = fs.readFileSync(file, 'utf8');
    for (const [, target] of text.matchAll(/\[[^\]]*\]\(([^)]+)\)/g)) {
      if (/^(?:[a-z]+:|\/\/)/i.test(target) || target.startsWith('#')) continue;
      const localTarget = decodeURIComponent(target.split('#', 1)[0]);
      assert.ok(fs.existsSync(path.resolve(path.dirname(file), localTarget)), `${path.relative(root, file)} -> ${target}`);
    }
  }
  const index = fs.readFileSync(path.join(root, 'docs/plugins/README.md'), 'utf8');
  for (const page of guideNames.slice(1)) assert.ok(index.includes(page), `guide index omits ${page}`);
  for (const id of exampleIds) assert.ok(index.includes(id), `guide index omits ${id}`);
});

test('plugin author guides warn about sensitive after-auth header inputs', () => {
  for (const name of ['README.md', 'hooks-and-stages.md', 'host-api.md', 'troubleshooting.md', 'middleware-api.md']) {
    const text = fs.readFileSync(path.join(root, 'docs/plugins', name), 'utf8');
    assert.match(text, /after_auth/);
    assert.match(text, /认证|Authorization/);
    assert.match(text, /信任|审阅/);
  }
});

test('all example packs declare executable hooks and their required capabilities', () => {
  for (const id of exampleIds) {
    const base = path.join(root, 'examples/middleware', id);
    const readmePath = path.join(base, 'README.md');
    assert.ok(fs.existsSync(readmePath), `${id} needs install and validation instructions`);
    const exampleReadme = fs.readFileSync(readmePath, 'utf8');
    assert.match(exampleReadme, /安装与验证/);
    assert.match(exampleReadme, /test:middleware-docs/);
    const manifest = JSON.parse(fs.readFileSync(path.join(base, 'plugin.json'), 'utf8'));
    assert.equal(manifest.schema_version, 1, `${id} schema version`);
    assert.equal(manifest.id, manifest.contributes.middleware.descriptor.id, `${id} manifest/descriptor identity`);
    const contribution = manifest.contributes.middleware;
    assert.equal(contribution.file, 'middleware.js', `${id} entry file`);
    const descriptor = contribution.descriptor;
    assert.equal(descriptor.api_version, 1, `${id} API version`);
    assert.ok(['request', 'response', 'recovery', 'both'].includes(descriptor.lane), `${id} lane`);
    assert.ok(['transform', 'schedule'].includes(descriptor.kind), `${id} kind`);
    assert.ok(['policy', 'perAttempt', 'inlineRemote', 'imageLimit', 'preBridge', 'forceReasoning', 'postBridgeCross', 'postBridgePlaintext', 'postBridgeEncrypted', 'postBridgeReminder', 'wire', 'retryRecovery', 'response'].includes(descriptor.stage), `${id} stage`);
    const script = fs.readFileSync(path.join(base, contribution.file), 'utf8');
    new vm.Script(script, { filename: `${id}/middleware.js` });
    for (const hook of descriptor.hooks) {
      assert.ok(allowedHooks.has(hook), `${id} declares unsupported hook ${hook}`);
      assert.match(script, new RegExp(`function\\s+${hook}\\s*\\(`), `${id} must define ${hook}`);
      if (requiredCapability[hook]) assert.ok(descriptor.capabilities.includes(requiredCapability[hook]), `${id} ${hook} needs ${requiredCapability[hook]}`);
    }
    for (const capability of descriptor.capabilities) assert.ok(allowedCapabilities.has(capability), `${id} declares unsupported capability ${capability}`);
    if (/host\.retry\./.test(script)) assert.ok(descriptor.capabilities.includes('retry.request'), `${id} host.retry needs retry.request`);
    if (/host\.accounts\.(?:update|recordFailure|recordSuccess)/.test(script)) assert.ok(descriptor.capabilities.includes('account.write'), `${id} account writes need account.write`);
  }
});

test('request-header fixture returns a request-header patch through the checked-in SDK', () => {
  const { result } = resolveHook('request-header', 'onRequestHeaders', { headers: {}, phase: 'after_auth' });
  assert.equal(result.value.headers['x-ai-switch-example'], 'docs');
});

test('response-transform fixture rewrites JSON and leaves unrelated fields intact', () => {
  const body = { output_text: 'hello', debug: true };
  const { result, descriptor } = resolveHook('response-transform', 'onResponse', body);
  assert.ok(descriptor.capabilities.includes('response.transform'));
  assert.equal(result.debug, undefined);
  assert.equal(result.output_text, 'hello');
});

test('custom retry fixture uses a bounded policy and only decides before output', () => {
  const { result, seen, descriptor } = resolveHook('retry-on-custom-error', 'onFailure', { phase: 'before_output', code: 'TEMP_BUSY', message: 'try later' });
  const policy = resolveHook('retry-on-custom-error', 'policy', descriptor.defaults, { domain: 'request' }).result;
  assert.equal(policy.retry_count, 1);
  assert.equal(policy.failover_enabled, false);
  assert.equal(seen.event.phase, 'before_output');
  assert.equal(seen.rules[0].id, 'temporary-overload');
  assert.equal(result.actions[0].type, 'retry');
  assert.equal(result.actions[0].class, 'capacity');
  assert.equal(resolveHook('retry-on-custom-error', 'onFailure', { phase: 'stream', code: 'TEMP_BUSY' }).result, null);
});

test('account-health fixture records a health action without taking over response retry', () => {
  const { result, seen } = resolveHook('account-health', 'onFailure', { phase: 'account_failure', message: 'classified failure' });
  assert.equal(seen.event.phase, 'account_failure');
  assert.equal(result.actions[0].type, 'account.failure');
  assert.equal(result.actions[0].threshold, 10);
});
