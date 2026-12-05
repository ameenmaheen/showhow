import { deepStrictEqual } from 'node:assert/strict';
import { execFileSync } from 'node:child_process';

const metadata = JSON.parse(
  execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--locked', '--offline'], {
    encoding: 'utf8',
  }),
);
const expected = {
  'showhow-app': ['showhow-core', 'showhow-infra', 'showhow-platform'],
  'showhow-core': [],
  'showhow-infra': ['showhow-core'],
  'showhow-platform': ['showhow-core'],
};

const members = metadata.packages.filter(({ id }) => metadata.workspace_members.includes(id));
deepStrictEqual(members.map(({ name }) => name).sort(), Object.keys(expected));
for (const member of members) {
  const workspaceDependencies = member.dependencies
    .filter(({ name, path }) => path || name.startsWith('showhow-'))
    .map(({ name }) => name)
    .sort();
  deepStrictEqual(workspaceDependencies, expected[member.name], member.name);
}
const core = members.find(({ name }) => name === 'showhow-core');
deepStrictEqual(core.dependencies.map(({ name }) => name), ['serde']);
console.log('Production workspace membership and crate boundaries passed.');
