import { parseMermaid } from 'beautiful-mermaid';
import hcl from 'hcl2-parser';
import { parse, parseAllDocuments } from 'yaml';

export const formats = ['mermaid', 'compose', 'kubernetes', 'terraform'];

function component(name) {
  if (/postgres|mysql|mongo|database|dynamodb|\bdb\b|_db_/i.test(name)) return 'Database';
  if (/redis|cache/i.test(name)) return 'Cache';
  if (/rabbitmq|kafka|queue|_sqs/i.test(name)) return 'Queue';
  if (/bucket|storage/i.test(name)) return 'Storage';
  if (/lambda|function/i.test(name)) return 'Function';
  return 'Service';
}

function mermaid(source) {
  if (!/^\s*(flowchart|graph)\s+(LR|TD|TB)\b/m.test(source)) {
    throw new Error('Expected a Mermaid flowchart or graph with LR, TD or TB direction');
  }
  const graph = parseMermaid(source);
  const nodes = new Map();
  for (const { id, label, shape } of graph.nodes.values()) {
    nodes.set(id, { id, label, kind: shape === 'cylinder' ? 'Database' : component(label) });
  }
  function group(subgraph, parent) {
    const id = `group:${subgraph.id}`;
    nodes.set(id, { id, parent, label: subgraph.label, kind: 'Cluster' });
    for (const member of subgraph.nodeIds) {
      if (nodes.has(member)) nodes.get(member).parent = id;
    }
    for (const child of subgraph.children) group(child, id);
  }
  for (const subgraph of graph.subgraphs) group(subgraph);
  const edges = graph.edges.flatMap(({ source, target, label, hasArrowStart, hasArrowEnd }) => {
    const links = [];
    if (hasArrowEnd || !hasArrowStart) links.push({ from: source, to: target, label });
    if (hasArrowStart) links.push({ from: target, to: source, label });
    return links;
  });
  return { direction: graph.direction === 'LR' ? 'right' : 'down', nodes: [...nodes.values()], edges };
}

function compose(source) {
  const services = parse(source, { maxAliasCount: 50 })?.services;
  if (!services || Array.isArray(services) || typeof services !== 'object') throw new Error('Expected Compose services');
  const nodes = [], edges = [];
  for (const [id, service] of Object.entries(services)) {
    nodes.push({ id, label: id, kind: component(`${id} ${service?.image ?? ''}`) });
    const dependencies = service?.depends_on ?? [];
    for (const to of Array.isArray(dependencies) ? dependencies : Object.keys(dependencies)) {
      edges.push({ from: id, to });
    }
  }
  return { nodes, edges };
}

function kubernetes(source) {
  const nodes = [], edges = [], services = [], workloads = [];
  const namespaces = new Set();
  for (const document of parseAllDocuments(source)) {
    if (document.errors.length) throw document.errors[0];
    const resource = document.toJS({ maxAliasCount: 50 });
    for (const item of resource?.kind === 'List' ? resource.items : [resource]) {
      if (!['Service', 'Deployment', 'StatefulSet', 'DaemonSet', 'Pod'].includes(item?.kind)) continue;
      const namespace = item.metadata?.namespace ?? 'default';
      const name = item.metadata?.name;
      if (!name) throw new Error(`Missing metadata.name on ${item.kind}`);
      if (!namespaces.has(namespace)) {
        namespaces.add(namespace);
        nodes.push({ id: namespace, kind: 'Cluster', label: namespace });
      }
      const id = `${namespace}/${item.kind}/${name}`;
      const service = item.kind === 'Service';
      nodes.push({ id, parent: namespace, kind: service ? 'LoadBalancer' : component(name), label: name });
      if (service) services.push({ id, namespace, selector: item.spec?.selector });
      else workloads.push({ id, namespace, labels: (item.kind === 'Pod' ? item : item.spec?.template)?.metadata?.labels });
    }
  }
  for (const service of services) {
    const selectors = Object.entries(service.selector ?? {});
    for (const workload of workloads) {
      if (service.namespace === workload.namespace && selectors.length &&
          selectors.every(([key, value]) => workload.labels?.[key] === value)) {
        edges.push({ from: service.id, to: workload.id });
      }
    }
  }
  return { nodes, edges };
}

function terraform(source) {
  const [config, error] = hcl.parseToObject(source);
  if (error || !config) throw new Error('Cannot parse Terraform HCL');
  const nodes = [], edges = [], resources = new Map();
  for (const [type, instances] of Object.entries(config.resource ?? {})) {
    for (const [name, blocks] of Object.entries(instances)) {
      const id = `${type}.${name}`;
      nodes.push({ id, kind: component(type), label: id });
      resources.set(id, blocks);
    }
  }
  function references(value, targets) {
    if (value && typeof value === 'object') {
      for (const child of Object.values(value)) references(child, targets);
    } else if (typeof value === 'string') {
      for (const [, expression] of value.matchAll(/\$\{([^}]*)\}/g)) {
        for (const [address] of expression.matchAll(/(?<![\w.-])[\w-]+\.[\w-]+/g)) {
          if (resources.has(address)) targets.add(address);
        }
      }
    }
  }
  for (const [from, blocks] of resources) {
    const targets = new Set();
    references(blocks, targets);
    for (const to of targets) if (from !== to) edges.push({ from, to });
  }
  return { nodes, edges };
}

export function discover(format, source) {
  if (!formats.includes(format)) throw new Error(`Expected ${formats.join(', ')}`);
  const graph = { mermaid, compose, kubernetes, terraform }[format](source);
  if (!graph.nodes.length) throw new Error(`No supported ${format} nodes found`);
  return graph;
}