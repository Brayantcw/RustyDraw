import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport } from '@modelcontextprotocol/sdk/client/stdio.js';

test('MCP client can discover, validate, generate, edit and render over stdio', async () => {
  const client = new Client({ name: 'integration', version: '1.0.0' });
  const transport = new StdioClientTransport({
    command: process.execPath, args: [fileURLToPath(new URL('./index.mjs', import.meta.url)), 'mcp'],
    env: { ...process.env, RUSTYDRAW_BIN: process.env.RUSTYDRAW_BIN || fileURLToPath(new URL('../target/debug/rustydraw', import.meta.url)) },
  });
  try {
    await client.connect(transport);
    assert.equal((await client.listTools()).tools.length, 5);
    async function call(name, args) {
      const reply = await client.callTool({ name, arguments: args });
      assert.ok(!reply.isError, reply.content[0].text);
      return reply.content[0].text;
    }
    const graph = JSON.parse(await call('discover', { format: 'mermaid', source: 'flowchart TD\nA[App] --> B[(Database)]' }));
    assert.equal(JSON.parse(await call('validate', graph)).edges, 1);
    const document = JSON.parse(await call('generate', graph));
    const edited = JSON.parse(await call('edit', { document, operations: [{ op: 'rename', id: 1, label: 'New' }] }));
    assert.equal(edited.shapes[0].label, 'New');
    assert.deepEqual(edited.shapes[0].pos, document.shapes[0].pos);
    assert.match(await call('svg', graph), /<svg/);
    assert.equal((await client.callTool({ name: 'validate', arguments: { nodes: [] } })).isError, true);
  } finally {
    await client.close();
  }
});