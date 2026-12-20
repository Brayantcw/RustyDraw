import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { CallToolRequestSchema, ListToolsRequestSchema } from '@modelcontextprotocol/sdk/types.js';
import { discover, formats } from './import.mjs';

const binary = process.env.RUSTYDRAW_BIN || fileURLToPath(new URL('../target/release/rustydraw', import.meta.url));

function run(command, input) {
  const result = spawnSync(binary, [command], {
    input: JSON.stringify(input), encoding: 'utf8', timeout: 30000, maxBuffer: 16 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(result.stderr.trim() || `RustyDraw failed: ${command}`);
  return result.stdout.trimEnd();
}

function convert(format, source) {
  const graph = discover(format, source);
  run('validate', graph);
  return JSON.stringify(graph, null, 2);
}

function object(properties, required = Object.keys(properties)) {
  return { type: 'object', properties, required, additionalProperties: false };
}

async function serve() {
  const architecture = JSON.parse(run('schema'));
  const id = { type: 'integer', minimum: 0, maximum: Number.MAX_SAFE_INTEGER };
  const label = { type: 'string' };
  const kind = architecture.properties.nodes.items.properties.kind;
  const operations = { type: 'array', minItems: 1, items: { oneOf: [
    object({ op: { const: 'rename' }, id, label }),
    object({ op: { const: 'remove' }, id }),
    object({ op: { const: 'add' }, kind, label, pos: { type: 'array', items: { type: 'number' }, minItems: 2, maxItems: 2 } }, ['op', 'kind', 'label']),
    object({ op: { const: 'connect' }, from: id, to: id, label }, ['op', 'from', 'to']),
  ] } };
  const tools = [
    { name: 'discover', description: 'Convert source text to a validated architecture spec. No filesystem access.',
      inputSchema: object({ format: { type: 'string', enum: formats }, source: { type: 'string' } }) },
    { name: 'validate', description: 'Check an architecture spec and return counts.', inputSchema: architecture },
    { name: 'generate', description: 'Create an editable RustyDraw document from an architecture spec.', inputSchema: architecture },
    { name: 'svg', description: 'Render an architecture spec to SVG markup.', inputSchema: architecture },
    { name: 'edit', description: 'Return a modified native document. Use numeric document IDs. Adds and connections each allocate next_id + 1. Existing positions are preserved.',
      inputSchema: object({ document: { type: 'object', description: 'Complete native document from generate or the editor' }, operations }) },
  ];
  const server = new Server({ name: 'rustydraw', version: '0.1.0' }, { capabilities: { tools: {} } });
  server.setRequestHandler(ListToolsRequestSchema, () => ({ tools }));
  server.setRequestHandler(CallToolRequestSchema, ({ params: { name, arguments: args } }) => {
    try {
      if (!tools.some(tool => tool.name === name)) throw new Error('Unknown RustyDraw tool');
      const text = name === 'discover' ? convert(args.format, args.source) : run(name, args);
      return { content: [{ type: 'text', text }] };
    } catch (error) {
      return { isError: true, content: [{ type: 'text', text: error.message }] };
    }
  });
  await server.connect(new StdioServerTransport());
}

try {
  const [command, format] = process.argv.slice(2);
  if (command === 'mcp') await serve();
  else if (command === 'import' && formats.includes(format)) console.log(convert(format, readFileSync(0, 'utf8')));
  else throw new Error(`Usage: node agent/index.mjs mcp | import <${formats.join('|')}>`);
} catch (error) {
  console.error(JSON.stringify({ error: error.message }));
  process.exitCode = 1;
}