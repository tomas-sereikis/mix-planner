import js from '@eslint/js';
import globals from 'globals';
import prettier from 'eslint-config-prettier';

export default [
  { ignores: ['node_modules/', 'src-tauri/', '.superpowers/', 'qa/shots/'] },
  js.configs.recommended,
  {
    languageOptions: { ecmaVersion: 2024, sourceType: 'module' },
    rules: {
      'max-lines': ['error', { max: 600 }],
      complexity: ['error', 30],
      'max-depth': ['error', 5],
      'max-params': ['error', 6],
      eqeqeq: ['error', 'always', { null: 'ignore' }],
      'no-var': 'error',
      'prefer-const': ['error', { destructuring: 'all' }],
      'no-implicit-coercion': ['error', { boolean: false, number: false }],
      'no-eval': 'error',
      'no-implied-eval': 'error',
      'no-shadow': [
        'error',
        {
          builtinGlobals: false,
          hoist: 'never',
          allow: ['m', 'x', 't', 'i', 'k', 'n', 's', 'a', 'b', 'd', 'c', 'e', 'g', 'v', 'w', 'q', 'r', 'f', 'p', 'l'],
        },
      ],
      'no-unused-vars': ['error', { argsIgnorePattern: '^_' }],
    },
  },
  { files: ['ui/**'], languageOptions: { globals: globals.browser } },
  { files: ['tests/**', 'scripts/**'], languageOptions: { globals: globals.node } },
  {
    files: ['qa/**'],
    languageOptions: { globals: { ...globals.node, ...globals.browser, mixPlanner: 'readonly' } },
    rules: { complexity: 'off' },
  },
  prettier,
];
