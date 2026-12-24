//! The text of every file `matcha create plugin` and `matcha create
//! provider|step --package` write. Pure: slug and options in, file content
//! out, so the shapes are tested without a disk.

use crate::naming::{camel, pascal};
use crate::template::CORE_VERSION;

/// What a package adds to an app. The three kinds of the green-tea catalogue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plugin,
    Provider,
    Step,
}

impl Kind {
    pub fn parse(kind: &str) -> Option<Kind> {
        match kind {
            "plugin" => Some(Kind::Plugin),
            "provider" => Some(Kind::Provider),
            "step" => Some(Kind::Step),
            _ => None,
        }
    }

    /// As typed on the command line, and as `greenTea.kind` spells it.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Plugin => "plugin",
            Kind::Provider => "provider",
            Kind::Step => "step",
        }
    }

    /// The exported factory: `algo` for a plugin, `algoProvider`, `algoStep`.
    pub fn factory_name(self, slug: &str) -> String {
        match self {
            Kind::Plugin => camel(slug),
            Kind::Provider => camel(slug) + "Provider",
            Kind::Step => camel(slug) + "Step",
        }
    }
}

/// A provider as a base class. The package applies no decorator: core keys its
/// metadata with module-local symbols, so one applied through the package's own
/// copy of core would be invisible to the app's. The app decorates a subclass.
fn provider_base(slug: &str) -> String {
    let class = pascal(slug) + "Provider";
    let fun = Kind::Provider.factory_name(slug);
    format!(
        "export interface {class}Options {{
  /** The token `provide()` returns its value under. It must match the `provides` of your `@Provider`. */
  provides?: string;
}}

/** What `{fun}()` returns: extend it, and override either method. */
export interface {class} {{
  /** Builds the value once, at boot. Throwing here fails `listen()` and `app.boot()`. */
  provide(): Promise<Record<string, unknown>>;
  /** Releases what `provide()` opened, when the app closes. */
  dispose(): Promise<void>;
}}

/**
 * A provider base class. Decorate the subclass in your own module:
 * `@Provider({{ provides: '{slug}' }}) class {pascal} extends {fun}() {{}}`
 */
export function {fun}(options: {class}Options = {{}}): new () => {class} {{
  const provides = options.provides ?? '{slug}';

  return class implements {class} {{
    async provide(): Promise<Record<string, unknown>> {{
      return {{ [provides]: null }};
    }}

    async dispose(): Promise<void> {{}}
  }};
}}
",
        pascal = pascal(slug)
    )
}

/// A step as a base class, undecorated for the same reason as `provider_base`.
fn step_base(slug: &str) -> String {
    let class = pascal(slug) + "Step";
    let fun = Kind::Step.factory_name(slug);
    format!(
        "export interface {class}Options {{
  /** The token `run()` returns its value under. It must match the `provides` of your `@Step`. */
  provides?: string;
}}

/** What `{fun}()` returns: extend it, and override `run`. */
export interface {class} {{
  /** Computes the value, once per request. `ctx` holds the tokens your `@Step` lists in `needs`. */
  run(ctx: Record<string, unknown>): Promise<Record<string, unknown>>;
}}

/**
 * A step base class. Decorate the subclass in your own module:
 * `@Step({{ provides: '{slug}', needs: ['req'] }}) class {pascal} extends {fun}() {{}}`
 */
export function {fun}(options: {class}Options = {{}}): new () => {class} {{
  const provides = options.provides ?? '{slug}';

  return class implements {class} {{
    async run(_ctx: Record<string, unknown>): Promise<Record<string, unknown>> {{
      return {{ [provides]: null }};
    }}
  }};
}}
",
        pascal = pascal(slug)
    )
}

/// The plugin itself, the same in both modes. It follows the official
/// plugins' convention: one string is the plugin name, the node name and the
/// token, and `provides` renames it, so two instances can sit side by side.
pub fn factory(slug: &str) -> String {
    let fun = camel(slug);
    let opts = format!("{}Options", pascal(slug));
    format!(
        "import type {{ Plugin }} from '@green-tea/core';

export interface {opts} {{
  /** The token this plugin provides. Change it to mount two instances side by side. */
  provides?: string;
}}

export function {fun}(options: {opts} = {{}}): Plugin {{
  const provides = options.provides ?? '{slug}';

  return {{
    name: provides,
    mount({{ scope }}) {{
      scope.add({{
        kind: 'provider',
        name: provides,
        needs: [],
        provides: [provides],
        run: () => ({{ [provides]: null }}),
      }});
    }},
  }};
}}
"
    )
}

pub const JSR_BANNER: &str = "JSR is recommended. It records which runtimes a package supports (Node, Deno, Bun, workerd), and the green-tea plugin listing shows that for every plugin.";

pub struct Package {
    pub kind: Kind,
    pub slug: String,
    pub scope: String,
    /// `Some(name)` when it also publishes to npm.
    pub npm: Option<String>,
}

impl Package {
    fn jsr_name(&self) -> String {
        format!("@{}/{}", self.scope, self.slug)
    }

    fn source(&self) -> String {
        match self.kind {
            Kind::Plugin => factory(&self.slug),
            Kind::Provider => provider_base(&self.slug),
            Kind::Step => step_base(&self.slug),
        }
    }
}

/// Every file of a package, as (path relative to the package root, content).
pub fn package(p: &Package) -> Vec<(String, String)> {
    let mut files = vec![
        ("deno.json".to_string(), deno_json(p)),
        ("package.json".to_string(), package_json(p)),
        ("src/index.ts".to_string(), p.source()),
        (format!("test/{}.test.ts", p.slug), test_ts(p)),
        ("README.md".to_string(), readme(p)),
        (
            "CHANGELOG.md".to_string(),
            "# Changelog\n\n## [Unreleased]\n\n- First version.\n".to_string(),
        ),
        ("LICENSE".to_string(), license(p)),
        (
            ".gitignore".to_string(),
            "node_modules\ndist\n.DS_Store\n".to_string(),
        ),
    ];
    if p.npm.is_some() {
        files.push(("tsconfig.json".to_string(), TSCONFIG.to_string()));
    }
    files
}

fn deno_json(p: &Package) -> String {
    format!(
        r#"{{
  "name": "{name}",
  "version": "0.1.0",
  "license": "MIT",
  "exports": "./src/index.ts",
  "nodeModulesDir": "auto",
  "imports": {{
    "@green-tea/core": "npm:@green-tea/core@{CORE_VERSION}"
  }},
  "tasks": {{
    "test": "deno test --allow-env --allow-read"
  }},
  "publish": {{
    "include": ["src", "README.md", "CHANGELOG.md", "LICENSE", "deno.json"]
  }}
}}
"#,
        name = p.jsr_name()
    )
}

const ENGINES: &str = r#"  "engines": {
    "node": ">=22.18",
    "deno": ">=2",
    "bun": ">=1.3"
  },"#;

fn package_json(p: &Package) -> String {
    let kind = p.kind.word();
    match &p.npm {
        None => format!(
            r#"{{
  "name": "{name}",
  "version": "0.1.0",
  "private": true,
  "license": "MIT",
  "type": "module",
{ENGINES}
  "greenTea": {{
    "kind": "{kind}"
  }},
  "scripts": {{
    "test": "node --test test/*.test.ts"
  }},
  "devDependencies": {{
    "@green-tea/core": "{CORE_VERSION}",
    "@types/node": "^22"
  }}
}}
"#,
            name = p.jsr_name()
        ),
        Some(npm) => format!(
            r#"{{
  "name": "{npm}",
  "version": "0.1.0",
  "license": "MIT",
  "type": "module",
  "exports": {{
    ".": {{
      "types": "./dist/index.d.ts",
      "import": "./dist/index.js"
    }}
  }},
  "files": ["dist"],
{ENGINES}
  "greenTea": {{
    "kind": "{kind}"
  }},
  "scripts": {{
    "build": "tsc",
    "prepublishOnly": "npm run build",
    "test": "node --test test/*.test.ts"
  }},
  "devDependencies": {{
    "@green-tea/core": "{CORE_VERSION}",
    "@types/node": "^22",
    "typescript": "^5"
  }}
}}
"#
        ),
    }
}

const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "es2022",
    "module": "nodenext",
    "moduleResolution": "nodenext",
    "declaration": true,
    "outDir": "dist",
    "rootDir": "src",
    "strict": true,
    "skipLibCheck": true
  },
  "include": ["src"]
}
"#;

fn test_ts(p: &Package) -> String {
    match p.kind {
        Kind::Plugin => plugin_test(p),
        Kind::Provider => base_class_test(p, "Provider", "providers", ""),
        Kind::Step => base_class_test(p, "Step", "steps", ", needs: ['req']"),
    }
}

/// The app side of a provider or step package: a decorated subclass, read by a
/// handler. The decorators are called as functions, because Node runs this file
/// by stripping types and has no decorator syntax.
fn base_class_test(p: &Package, decorator: &str, key: &str, needs: &str) -> String {
    let fun = p.kind.factory_name(&p.slug);
    let slug = &p.slug;
    format!(
        "import {{ strict as assert }} from 'node:assert';
import {{ test }} from 'node:test';

import {{ createApp, Module, {decorator} }} from '@green-tea/core';

import {{ {fun} }} from '../src/index.ts';

// Decorators are called as functions here: `node --test` strips types and has no decorator syntax.
// In an app, write @{decorator}(...) above the class.
function appWith(token: string, Base: ReturnType<typeof {fun}>) {{
  class Subject extends Base {{}}
  {decorator}({{ provides: token{needs} }})(Subject);

  class AppModule {{}}
  Module({{ mountpoint: '/', {key}: [Subject], controllers: [] }})(AppModule);

  return createApp({{ modules: [AppModule] }});
}}

test('boots, and puts its token in the graph', async () => {{
  const app = appWith('{slug}', {fun}());
  await app.boot();
  assert.ok(app.graph().nodes.some((node) => node.provides.includes('{slug}')));
}});

test('provides renames the token', async () => {{
  const app = appWith('{slug}-2', {fun}({{ provides: '{slug}-2' }}));
  await app.boot();
  assert.ok(app.graph().nodes.some((node) => node.provides.includes('{slug}-2')));
}});

test('returns its value under the token', async () => {{
  const Base = {fun}({{ provides: 'renamed' }});
  assert.deepEqual(Object.keys(await new Base().{method}), ['renamed']);
}});
",
        method = if p.kind == Kind::Step {
            "run({})"
        } else {
            "provide()"
        }
    )
}

fn plugin_test(p: &Package) -> String {
    let fun = camel(&p.slug);
    let slug = &p.slug;
    format!(
        "import {{ strict as assert }} from 'node:assert';
import {{ test }} from 'node:test';

import {{ createApp }} from '@green-tea/core';

import {{ {fun} }} from '../src/index.ts';

test('mounts, boots, and puts its token in the graph', async () => {{
  const app = createApp({{ modules: [], plugins: [{fun}()] }});
  await app.boot();
  assert.ok(app.graph().nodes.some((node) => node.provides.includes('{slug}')));
}});

test('two instances mount side by side under different tokens', async () => {{
  const app = createApp({{ modules: [], plugins: [{fun}(), {fun}({{ provides: '{slug}-2' }})] }});
  await app.boot();
}});

test('two instances under one name are refused', () => {{
  assert.throws(() => createApp({{ modules: [], plugins: [{fun}(), {fun}()] }}), /two plugins are named/);
}});
"
    )
}

/// MIT as a starting point, which the README tells the author to change. The
/// holder is the scope, the closest thing to an author matcha knows.
fn license(p: &Package) -> String {
    // Whole years since the epoch, averaged over leap years: a copyright line
    // needs the year, not the date, and this needs no dependency.
    let year = 1970
        + std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 31_556_952)
            .unwrap_or(0);
    let scope = &p.scope;
    format!(
        "MIT License

Copyright (c) {year} {scope}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the \"Software\"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"
    )
}

/// The README's Usage section: a plugin is registered, a base class is extended.
fn usage(p: &Package) -> String {
    let jsr = p.jsr_name();
    let fun = p.kind.factory_name(&p.slug);
    let slug = &p.slug;
    let (decorator, key, needs, may) = match p.kind {
        Kind::Plugin => {
            return format!(
                "```ts
import {{ createApp }} from '@green-tea/core';
import {{ {fun} }} from '{jsr}';

const app = createApp({{ modules: [AppModule], plugins: [{fun}()] }});
```
"
            )
        }
        Kind::Provider => ("Provider", "providers", "", "`provide` or `dispose`"),
        Kind::Step => ("Step", "steps", ", needs: ['req']", "`run`"),
    };
    let class = pascal(slug);
    format!(
        "```ts
import {{ Module, {decorator} }} from '@green-tea/core';
import {{ {fun} }} from '{jsr}';

@{decorator}({{ provides: '{slug}'{needs} }})
export class {class} extends {fun}() {{}}

@Module({{ mountpoint: '/', {key}: [{class}], controllers: [] }})
export class AppModule {{}}
```

You decorate the subclass in your own module, so the token stays yours, and you may override {may}.
A handler asks for the value with `@needs('{slug}')`.

To rename the token, change it in both places: `{fun}({{ provides: 'other' }})` and
`@{decorator}({{ provides: 'other'{needs} }})`. Boot fails if they differ.
"
    )
}

fn readme(p: &Package) -> String {
    let jsr = p.jsr_name();
    let kind = p.kind.word();
    let usage = usage(p);
    let npm_install = match &p.npm {
        Some(npm) => format!("\nOr from npm:\n\n```bash\nnpm i {npm}\n```\n"),
        None => String::new(),
    };
    format!(
        "# {jsr}

> {JSR_BANNER}

What this {kind} adds to a green-tea app, in one or two sentences.

## Runtimes

| Runtime | Supported | Why not |
|---|---|---|
| Node | | |
| Deno | | |
| Bun | | |
| workerd (edge) | | |

Fill in every row. The green-tea plugin listing asks for a reason beside each runtime this does not support.

## Install

```bash
npx jsr add {jsr}
```
{npm_install}
Needs `@green-tea/core@{CORE_VERSION}` or newer.

## Usage

{usage}
## License

MIT, as generated. Change `LICENSE` and the `license` fields in `deno.json` and `package.json`
if you publish under another.

## List it

Once it is published, add it to the green-tea plugin listing: https://green-tea.expressive-tea.io/plugins/#contribute
"
    )
}
