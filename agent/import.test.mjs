import assert from 'node:assert/strict';
import test from 'node:test';
import { discover } from './import.mjs';

test('Mermaid subgraphs, cylinders and labels', () => {
  const graph = discover('mermaid', 'flowchart LR\nsubgraph Backend\nA[App] -->|SQL| B[(DB)]\nend');
  assert.equal(graph.nodes.find(node => node.id === 'B').kind, 'Database');
  assert.equal(graph.nodes[0].parent, 'group:Backend');
  assert.equal(graph.edges[0].label, 'SQL');
});

test('Compose dependency forms without configuration values', () => {
  const graph = discover('compose', `services:
  web: {depends_on: [api]}
  api: {depends_on: {data: {condition: service_started}}, environment: {KEY: omitted}}
  data: {image: postgres}`);
  assert.equal(graph.nodes[2].kind, 'Database');
  assert.equal(graph.edges.length, 2);
  assert.ok(!JSON.stringify(graph).includes('omitted'));
});

test('Kubernetes selectors respect namespaces', () => {
  const graph = discover('kubernetes', `kind: Service
metadata: {name: http}
spec: {selector: {app: web}}
---
kind: Deployment
metadata: {name: web}
spec: {template: {metadata: {labels: {app: web}}}}
---
kind: Pod
metadata: {namespace: other, name: web, labels: {app: web}}`);
  assert.deepEqual(graph.edges, [{ from: 'default/Service/http', to: 'default/Deployment/web' }]);
});

test('Terraform references are deduplicated', () => {
  const graph = discover('terraform', `resource "demo_service" "app" {
    db = demo_database.main.id
    host = demo_database.main.host
  }
  resource "demo_database" "main" {}`);
  assert.deepEqual(graph.edges, [{ from: 'demo_service.app', to: 'demo_database.main' }]);
});