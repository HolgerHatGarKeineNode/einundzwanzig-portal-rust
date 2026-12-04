/**
 * Finds user-visible text that bypasses `t()`. Every string literal and every piece of JSX text under `resources/js`
 * counts, wherever it stands: a prop, an object value, an array item, a call argument, a `??` fallback, a branch of a
 * ternary. The check follows each literal through names, objects, arrays, imports, function parameters and return
 * values to the places its value lands, and passes it over only where every one of them keeps it off the page: a `t()`
 * key, an import, a type, a comparison, a lookup key, a prop or object key that names no text (`NOT_TEXT`), the
 * argument of a call that renders nothing (`SILENT_CALLS`). A place the check does not know counts as visible.
 *
 * Known gaps, where a literal can reach the page unreported:
 * - the return value of a function prop on a portal component (`<Local render={() => 'X'} />`), whose prop is only
 *   called, never followed into the call's result;
 * - initial values of `useForm({…})` and the object form of `setData({…})`, both silent calls;
 * - values held by a silent constructor, such as `new Error('X').message` or `new Map([['k', 'X']]).get('k')`;
 * - a prop the deny-list names, such as `value` (outside `Input`/`Textarea`) or `name`, even where a portal component
 *   renders it.
 *
 * The rendered-page comparison only sees the states a probe reaches; this check sees every branch.
 * `translation.test.ts` runs it.
 */
import { join, relative } from 'node:path';

import ts from 'typescript';

import { ROOT, sourceFiles } from './translation-keys';

/**
 * `where` names the place the text lands: `text` for JSX text, `expression` for braces between tags, a prop name, the
 * key the text sits under when an object goes somewhere unknown, `name()` for a call argument.
 */
export type Literal = { file: string; line: number; where: string; text: string };

/** Paths (a folder or a file) whose text stays as written. */
export const UNTRANSLATED_PATHS: Record<string, string> = {
    'resources/js/pages/Docs/': "The API documentation is English only, as the PHP portal's docs views are.",
    'resources/js/components/docs/': 'The building blocks of the English-only API documentation.',
    'resources/js/pages/Dev/': 'The developer preview; `src/routes/dev.rs` is only routed in the local environment.',
    'resources/js/dev/': 'The fixtures of the developer preview.',
    // A page that reads a plate's `.label` would need this exemption removed.
    'resources/js/design/plates.ts':
        "Only the developer preview (`dev/showcase/foundations.tsx`) shows the plates' labels and texture notes.",
    'resources/js/lib/mill-chrome.ts':
        "nostr-mill's chrome as the PHP app's millAuth.js:11-44 sets it: CSS tokens and the brand name, no language.",
    'resources/js/lib/translation-keys.ts': 'Build tooling for `npm run i18n:keys`; no page imports it.',
    'resources/js/lib/translation-literals.ts': 'This check; no page imports it.',
};

/**
 * Text the PHP portal shows untranslated too (or that is no language at all), keyed `<where>: <text>`, with the
 * place in the PHP portal that does the same.
 */
export const UNTRANSLATED: Record<string, string> = {
    'text: OSM': "osm/place-picker.blade.php: `OSM {{ $place['osm_type'] }}/{{ $place['osm_id'] }}`",
    'alt: qrcode': 'auth/login.blade.php and auth/mobile-login.blade.php: `alt="qrcode"`',
    'alt: Logo': 'meetups/create.blade.php and courses/create.blade.php: `alt="Logo"` on the preview',
    'alt: Avatar': 'lecturers/edit.blade.php: `alt="Avatar"` on the preview',
    'title: … — EINUNDZWANZIG':
        'auth/app-handoff.blade.php and auth/mobile-nostr-launch.blade.php: the brand after the title',
    'placeholder: e.g. 2024': 'cities/edit.blade.php: `placeholder="e.g. 2024"`',
    'text: https://www.mappr.co/latitude-longitude-finder/': 'cities/create.blade.php: a link that shows its URL',
    'placeholder: https://example.com': 'meetups/create.blade.php and lecturers/edit.blade.php: an example URL',
    'placeholder: https://example.com/webhooks/einundzwanzig': 'settings/webhooks.blade.php: an example URL',
    'placeholder: https://t.me/gruppenname': 'meetups/create.blade.php: an example handle',
    'placeholder: benutzername': 'meetups/create.blade.php: an example handle',
    'placeholder: #gruppe:matrix.org': 'meetups/create.blade.php: an example handle',
    'placeholder: npub...': 'meetups/create.blade.php: an example key',
    'placeholder: npub1…': 'meetups/edit.blade.php: an example key',
    'placeholder: name@getalby.com': 'lecturers/edit.blade.php:247: an example address',
    'placeholder: https://...': 'services/edit.blade.php:118: an example URL',
    'placeholder: http://...onion': 'services/edit.blade.php:125: an example URL',
    'header: Authorization': "settings/api-tokens.blade.php:72: `['header' => 'Authorization']`, an HTTP header",
    // The Nostr login's toast: resources/js/nostrLogin.js (PHP app 593480a) writes these messages in English only.
    'heading: Authentication Error': 'resources/js/nostrLogin.js:236',
    'text: Login challenge missing. Please reload and try again.': 'resources/js/nostrLogin.js:115',
    'text: No Nostr signer found. Please install a Nostr browser extension.': 'resources/js/nostrLogin.js:121',
    'text: Could not sign Nostr login event. Please try again.': 'resources/js/nostrLogin.js:139',
    'text: Wallet returned an incompatible signature. Please try a different wallet.': 'resources/js/nostrLogin.js:153',
    'text: Authentication failed. Please try again.': 'resources/js/nostrLogin.js:164 and :221',
    'text: Wallet signature format incompatible. Please try a different wallet.': 'resources/js/nostrLogin.js:227',
    'text: Session expired. Please try again.': 'resources/js/nostrLogin.js:230',
    // These two it writes in German only.
    'text: Google-Anmeldung fehlgeschlagen. Bitte Nostr oder Lightning versuchen.': 'resources/js/nostrLogin.js:70',
    'text: Nostr-Connect abgebrochen. Google und Lightning bleiben verfügbar.': 'resources/js/nostrLogin.js:95 and :97',
    'expression: Signatur fehlgeschlagen':
        "settings/link-identity.blade.php:597: `e.message ?? 'Signatur fehlgeschlagen'`",
    'expression: Clearnet': 'services/landingpage.blade.php:130',
    'expression: Onion / Tor': 'services/landingpage.blade.php:144',
    'expression: Onion': "services/index.blade.php:241: `'label' => 'Onion'`",
    'expression: I2P': 'services/landingpage.blade.php:158',
    'expression: pkdns': 'services/landingpage.blade.php:172',
    // `App\Enums\SelfHostedServiceType::label()` returns the type names unwrapped.
    'expression: Alby': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: BTCPay Server': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: Electrum/Fulcrum Server': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: LNbits Server': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: Mempool': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: Nostr Blossom': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: Nostr Client': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: Nostr Relay': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: Pkarr DNS Server': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: Other': 'app/Enums/SelfHostedServiceType.php label()',
    'expression: Twitter/X': 'meetups/landingpage.blade.php:334',
    // OLD's MCP consent page (`resources/views/mcp/authorize.blade.php`, an override of laravel/mcp's view) is English only.
    'title: Authorize Application — EINUNDZWANZIG':
        "mcp/authorize.blade.php:32: `Authorize Application - {{ config('app.name') }}`",
    'text: Authorize': 'mcp/authorize.blade.php:61 and :122',
    'text: This application will be able to:': 'mcp/authorize.blade.php:65',
    'text: Use available MCP functionality.': 'mcp/authorize.blade.php:65',
    'text: Logged in as:': 'mcp/authorize.blade.php:73',
    'text: Permissions:': 'mcp/authorize.blade.php:80',
    'text: Cancel': 'mcp/authorize.blade.php:111',
    'expression: Authorize': 'mcp/authorize.blade.php:122',
    'expression: Authorizing...': "mcp/authorize.blade.php:145: `authorizeText.textContent = 'Authorizing...'`",
    'value: DELETE': 'mcp/authorize.blade.php: the hidden method field of the cancel form, never shown',
    'attribution: &copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors':
        'meetups/map.blade.php:141: the tile attribution',
};

/** Prop and object keys whose value is no text on the page. */
const NOT_TEXT = new Set(
    `
    key id name type className class style href src srcSet rel target role as method variant size color icon
    iconTrailing side align position kind domain mode tone autoComplete inputMode accept pattern url step
    inset htmlFor form lang dir loading decoding width height timeZone only except d viewBox fill stroke
    preserveAspectRatio vectorEffect xmlns points transform head-key property collapsible
    `
        .trim()
        .split(/\s+/),
);

/** The elements whose `value` is text on the page; elsewhere a `value` names a choice. */
const TEXT_VALUE = new Set(['Input', 'Textarea', 'input', 'textarea']);

/** The `aria-*` props that carry text; every other `aria-*` prop names a state or an id. */
const ARIA_TEXT = new Set(['aria-label', 'aria-description', 'aria-valuetext', 'aria-roledescription']);

/** Calls whose arguments never reach the page: class lists, routing, network, logging, DOM and string plumbing. */
const SILENT_CALLS =
    /^(cx|route|fetch|import|encodeURIComponent|encodeURI|Boolean|Number|parseInt|parseFloat|useForm|usePage|useRemember|(console|router|document|window|localStorage|sessionStorage|JSON)\.[\w.]+|[\w.]+\.(includes|startsWith|endsWith|split|join|indexOf|match|test|normalize|querySelector|querySelectorAll|getAttribute|setAttribute|removeAttribute|addEventListener|removeEventListener|on|off|once|toLocaleString|toLocaleDateString|toLocaleTimeString|get|has|delete|setError|clearErrors|reset|transform|post|put|patch|submit)|[\w.]*[pP]arams\.(set|append))$/;

/** `=` and the compound assignments that can store a text: `+=`, `??=`, `||=`, `&&=`. */
const ASSIGNMENTS = [
    ts.SyntaxKind.EqualsToken,
    ts.SyntaxKind.PlusEqualsToken,
    ts.SyntaxKind.QuestionQuestionEqualsToken,
    ts.SyntaxKind.BarBarEqualsToken,
    ts.SyntaxKind.AmpersandAmpersandEqualsToken,
];

/** Browser dialogs: their message is text on the screen, whatever object they hang off. */
const DIALOGS = /^(window\.)?(confirm|alert|prompt)$/;

/** Constructors whose arguments never reach the page. */
const SILENT_CONSTRUCTORS = /^(Error|TypeError|RangeError|URL|URLSearchParams|Date|RegExp|Map|Set|Intl\.\w+)$/;

/** String methods whose result carries the text on. */
const TEXT_METHODS =
    /^(trim|trimStart|trimEnd|toUpperCase|toLowerCase|slice|substring|replace|replaceAll|padStart|padEnd|concat|normalize|at|charAt)$/;

/** Array methods whose result holds elements of the array, and those whose callback receives them. */
const ELEMENT_RESULT = /^(find|findLast|at)$/;
const ARRAY_RESULT = /^(filter|slice|sort|toSorted|reverse|toReversed|concat|flat)$/;
const ELEMENT_CALLBACK = /^(find|findLast|findIndex|filter|map|flatMap|forEach|some|every)$/;

/**
 * Where a value sits inside what is being followed: an object key, `#n` for an array index, `#*` for any index. An
 * empty path is the text itself.
 */
type Path = readonly string[];

type Flow = { checker: ts.TypeChecker; reads: Map<ts.Symbol, ts.Identifier[]>; seen: Map<ts.Node, Set<string>> };

export function findLiterals(dir = join(ROOT, 'resources/js')): Literal[] {
    const files = sourceFiles(dir);
    const program = ts.createProgram(files, compilerOptions());
    const checker = program.getTypeChecker();
    const sources = files.map((file) => program.getSourceFile(file)!);
    const reads = readsBySymbol(sources, checker);
    const found: Literal[] = [];

    for (const source of sources) {
        const path = relative(ROOT, source.fileName);
        const visit = (node: ts.Node) => {
            const text = literalText(node);
            if (text !== null && /\p{L}/u.test(text.replace(/<[^>]*>|&\w+;/g, ''))) {
                const { line } = source.getLineAndCharacterOfPosition(node.getStart());
                const landed = ts.isJsxText(node) ? ['text'] : follow(node, [], { checker, reads, seen: new Map() });
                for (const where of new Set(landed)) {
                    found.push({ file: path, line: line + 1, where, text: text.replace(/\s+/g, ' ').trim() });
                }
            }
            ts.forEachChild(node, visit);
        };
        visit(source);
    }

    return found;
}

/** The literals `findLiterals` reports that neither list accounts for. */
export function untranslated(literals: Literal[]): Literal[] {
    return literals.filter(
        ({ file, where, text }) =>
            !(`${where}: ${text}` in UNTRANSLATED) &&
            !Object.keys(UNTRANSLATED_PATHS).some((path) => file.startsWith(path)),
    );
}

/** The project's options, so `@/` imports resolve; without the libraries, which name resolution does not need. */
function compilerOptions(): ts.CompilerOptions {
    const config = ts.getParsedCommandLineOfConfigFile(
        join(ROOT, 'tsconfig.json'),
        {},
        {
            ...ts.sys,
            onUnRecoverableConfigFileDiagnostic: () => {},
        },
    );
    return { ...config?.options, noLib: true, types: [], noResolve: true };
}

/** The text a literal shows, with `…` for an interpolated value; `null` for a node that is no literal. */
function literalText(node: ts.Node): string | null {
    if (ts.isJsxText(node)) return node.text.trim() === '' ? null : node.text;
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return node.text;
    if (ts.isTemplateExpression(node))
        return node.head.text + node.templateSpans.map((span) => `…${span.literal.text}`).join('');
    return null;
}

/** The places a value lands, as `where` names; empty when every path keeps it off the page. */
function follow(node: ts.Node, path: Path, flow: Flow): string[] {
    // A path this deep only grows in a recursion the check cannot settle; it counts as visible.
    if (path.length > 6) return ['nested'];
    const key = path.join('.');
    const seen = flow.seen.get(node) ?? new Set<string>();
    if (seen.has(key)) return [];
    flow.seen.set(node, seen.add(key));

    const [child, parent] = climb(node);
    if (!parent) return [];

    if (('name' in parent && parent.name === child) || (ts.isBindingElement(parent) && parent.propertyName === child)) {
        return [];
    }

    /** An unknown place: the text itself is visible, an object shows the text under its key. */
    const lands = (where: string) => {
        const last = path.findLast((segment) => !segment.startsWith('#'));
        return last === undefined ? [where] : NOT_TEXT.has(last) ? [] : [last];
    };

    if (ts.isJsxAttribute(parent)) return attribute(parent, path, flow, lands);
    if (ts.isJsxSpreadAttribute(parent)) return path.length > 0 && notText(path[0]) ? [] : lands('spread');
    if (ts.isJsxExpression(parent)) return lands('expression');
    if (ts.isArrayLiteralExpression(parent)) {
        return follow(parent, [`#${parent.elements.indexOf(child as ts.Expression)}`, ...path], flow);
    }
    if (ts.isSpreadElement(parent) || ts.isSpreadAssignment(parent)) {
        const spread = ts.isSpreadElement(parent) && path[0]?.startsWith('#') ? ['#*', ...path.slice(1)] : path;
        return follow(parent.parent, spread, flow);
    }
    if (ts.isCallExpression(parent)) return argument(parent, child, path, flow, lands);
    if (ts.isNewExpression(parent)) {
        const callee = parent.expression.getText();
        return SILENT_CONSTRUCTORS.test(callee) ? [] : lands(`new ${callee}()`);
    }
    if (ts.isPropertyAssignment(parent) || ts.isShorthandPropertyAssignment(parent)) {
        if (ts.isPropertyAssignment(parent) && child === parent.name) return [];
        return follow(parent.parent, [propertyName(parent.name) ?? '*', ...path], flow);
    }
    if (
        (ts.isVariableDeclaration(parent) || ts.isParameter(parent) || ts.isBindingElement(parent)) &&
        child === parent.initializer
    ) {
        return bind(parent.name, path, flow, lands(parent.name.getText()));
    }
    if (ts.isBinaryExpression(parent)) {
        if (!ASSIGNMENTS.includes(parent.operatorToken.kind) || child !== parent.right) return [];
        const target = parent.left;
        if (ts.isIdentifier(target)) return bind(target, path, flow, lands(target.text));
        if (/\.style\.\w+$/.test(target.getText())) return [];
        const name = ts.isPropertyAccessExpression(target) ? target.name.text : null;
        return name !== null && NOT_TEXT.has(name) ? [] : lands(`= ${target.getText()}`);
    }
    if (ts.isReturnStatement(parent) || (ts.isArrowFunction(parent) && child === parent.body)) {
        const fn = ts.isArrowFunction(parent) ? parent : ts.findAncestor(parent, ts.isFunctionLike);
        return fn ? returned(fn, path, flow, lands) : lands('return');
    }
    if (ts.isForOfStatement(parent) && child === parent.expression) {
        const declaration = ts.isVariableDeclarationList(parent.initializer) && parent.initializer.declarations[0];
        if (!declaration || path.length === 0 || !path[0].startsWith('#')) return lands('for');
        return bind(declaration.name, path.slice(1), flow, lands('for'));
    }
    if (ts.isPropertyAccessExpression(parent) && child === parent.expression) {
        return member(parent, parent.name.text, path, flow);
    }
    if (ts.isElementAccessExpression(parent)) {
        if (child !== parent.expression || path.length === 0) return [];
        const index = parent.argumentExpression;
        if (ts.isStringLiteralLike(index) || ts.isNumericLiteral(index)) {
            const wanted = ts.isNumericLiteral(index) && path[0].startsWith('#') ? `#${index.text}` : index.text;
            return matches(path[0], wanted) ? follow(parent, path.slice(1), flow) : [];
        }
        return follow(parent, path.slice(1), flow);
    }
    if (
        ts.isImportDeclaration(parent) ||
        ts.isExportDeclaration(parent) ||
        ts.isExternalModuleReference(parent) ||
        ts.isImportTypeNode(parent) ||
        ts.isLiteralTypeNode(parent) ||
        ts.isModuleDeclaration(parent) ||
        ts.isCaseClause(parent) ||
        ts.isSwitchStatement(parent) ||
        ts.isConditionalExpression(parent) ||
        ts.isComputedPropertyName(parent) ||
        ts.isExpressionStatement(parent) ||
        ts.isTypeOfExpression(parent) ||
        ts.isPrefixUnaryExpression(parent) ||
        ts.isIfStatement(parent) ||
        ts.isWhileStatement(parent)
    ) {
        return [];
    }

    return lands(ts.SyntaxKind[parent.kind]);
}

/** The node a value ends up in once everything that hands it on unchanged is skipped, and that node's parent. */
function climb(node: ts.Node): [ts.Node, ts.Node | undefined] {
    let child = node;
    let parent = node.parent;
    while (parent && passesValueThrough(parent, child)) {
        child = parent;
        parent = parent.parent;
    }
    return [child, parent];
}

/** Whether `parent` hands the value of `child` on unchanged (or as part of a larger text). */
function passesValueThrough(parent: ts.Node, child: ts.Node): boolean {
    if (
        ts.isParenthesizedExpression(parent) ||
        ts.isAsExpression(parent) ||
        ts.isSatisfiesExpression(parent) ||
        ts.isNonNullExpression(parent) ||
        ts.isTypeAssertionExpression(parent) ||
        ts.isAwaitExpression(parent) ||
        ts.isTemplateSpan(parent) ||
        ts.isTemplateExpression(parent)
    ) {
        return true;
    }
    if (ts.isConditionalExpression(parent)) return child !== parent.condition;
    if (ts.isJsxExpression(parent)) return parent.parent !== undefined && ts.isJsxAttribute(parent.parent);
    if (ts.isBinaryExpression(parent)) {
        const operator = parent.operatorToken.kind;
        if (operator === ts.SyntaxKind.AmpersandAmpersandToken) return child === parent.right;
        return [ts.SyntaxKind.QuestionQuestionToken, ts.SyntaxKind.BarBarToken, ts.SyntaxKind.PlusToken].includes(
            operator,
        );
    }
    return false;
}

function notText(name: string): boolean {
    return (
        NOT_TEXT.has(name) ||
        /(ClassName|TestId)$|^(data-|on[A-Z])/.test(name) ||
        (name.startsWith('aria-') && !ARIA_TEXT.has(name))
    );
}

function matches(segment: string, wanted: string): boolean {
    if (segment === wanted || segment === '*' || wanted === '*') return true;
    return segment.startsWith('#') && wanted.startsWith('#') && (segment === '#*' || wanted === '#*');
}

function calleeText(call: ts.CallExpression): string {
    return call.expression.getText().replace(/\s+/g, '');
}

function propertyName(name: ts.PropertyName): string | null {
    if (ts.isIdentifier(name) || ts.isStringLiteralLike(name) || ts.isNumericLiteral(name)) return name.text;
    return null;
}

/** A value passed to a call: into the parameter of a function of the portal, or to an unknown callee. */
function argument(
    call: ts.CallExpression,
    child: ts.Node,
    path: Path,
    flow: Flow,
    lands: (where: string) => string[],
): string[] {
    if (child === call.expression) return [];
    const callee = calleeText(call);
    const index = call.arguments.indexOf(child as ts.Expression);
    if (/^(t|tChoice|([\w.]+\.)?setData)$/.test(callee) && index === 0) return [];
    if (callee === 'Object.values' && path.length > 0) return follow(call, ['#*', ...path.slice(1)], flow);
    if (callee === 'Object.entries' && path.length > 0) return follow(call, ['#*', '#1', ...path.slice(1)], flow);
    if (callee === 'Object.keys') return [];
    if (DIALOGS.test(callee)) return lands(`${callee.replace('window.', '')}()`);
    if (SILENT_CALLS.test(callee) || isFormatter(call.expression, flow.checker)) return [];

    const state = stateOfSetter(call.expression, flow.checker);
    if (state && index === 0) return bind(state, path, flow, lands(`${callee}()`));

    const fn = declaredFunction(call.expression, flow.checker);
    if (fn) {
        const parameter = fn.parameters[index];
        if (!parameter) return [];
        if (!parameter.dotDotDotToken) return bind(parameter.name, path, flow, lands(`${callee}()`));
    }
    return lands(`${callee}()`);
}

/** A prop: into the component when the portal declares it, else text unless the prop names none. */
function attribute(attribute: ts.JsxAttribute, path: Path, flow: Flow, lands: (where: string) => string[]): string[] {
    const name = attribute.name.getText();
    const element = attribute.parent.parent;
    const tag = element.tagName.getText();
    if (name === 'value' && !TEXT_VALUE.has(tag)) return [];
    if (notText(name)) return [];

    const component = ts.isIdentifier(element.tagName) ? declaredFunction(element.tagName, flow.checker) : undefined;
    const [props] = component?.parameters ?? [];
    return props ? bind(props.name, [name, ...path], flow, lands(name)) : lands(name);
}

/** A method of an `Intl` formatter, whose arguments are codes and whose output the browser localises. */
function isFormatter(callee: ts.Expression, checker: ts.TypeChecker): boolean {
    if (!ts.isPropertyAccessExpression(callee)) return false;
    let target: ts.Expression = callee.expression;
    if (ts.isIdentifier(target)) {
        const declaration = symbolOf(target, checker)?.declarations?.[0];
        if (!declaration || !ts.isVariableDeclaration(declaration) || !declaration.initializer) return false;
        target = declaration.initializer;
    }
    return ts.isNewExpression(target) && /^Intl\.\w+$/.test(target.expression.getText());
}

/** The state a `useState` setter writes: `[state, setState] = useState(…)` gives `state` for `setState`. */
function stateOfSetter(callee: ts.Expression, checker: ts.TypeChecker): ts.BindingName | undefined {
    const declaration = ts.isIdentifier(callee) ? symbolOf(callee, checker)?.declarations?.[0] : undefined;
    if (!declaration || !ts.isBindingElement(declaration) || !ts.isArrayBindingPattern(declaration.parent)) return;
    const [state, setter] = declaration.parent.elements;
    const holder = declaration.parent.parent;
    const initializer = ts.isVariableDeclaration(holder) ? holder.initializer : undefined;
    if (setter !== declaration || !state || ts.isOmittedExpression(state)) return;
    return initializer &&
        ts.isCallExpression(initializer) &&
        /^(React\.)?useState$/.test(initializer.expression.getText())
        ? state.name
        : undefined;
}

/** A value read off what is being followed: the property itself, a text method, or an array method. */
function member(access: ts.PropertyAccessExpression, name: string, path: Path, flow: Flow): string[] {
    const call = ts.isCallExpression(access.parent) && access.parent.expression === access ? access.parent : null;
    if (path.length === 0) {
        if (call && TEXT_METHODS.test(name)) return follow(call, [], flow);
        if (call && name === 'split') return follow(call, ['#*'], flow);
        return [];
    }
    const [first, ...rest] = path;
    if (!first.startsWith('#')) return first === name ? follow(access, rest, flow) : [];
    if (!call) return [];

    const landed: string[] = [];
    if (ELEMENT_RESULT.test(name)) landed.push(...follow(call, rest, flow));
    if (ARRAY_RESULT.test(name)) landed.push(...follow(call, ['#*', ...rest], flow));
    if (name === 'join' && rest.length === 0) landed.push(...follow(call, [], flow));
    if (ELEMENT_CALLBACK.test(name)) {
        const [callback] = call.arguments;
        if (callback && (ts.isArrowFunction(callback) || ts.isFunctionExpression(callback))) {
            const [element] = callback.parameters;
            if (element) landed.push(...bind(element.name, rest, flow, []));
        }
    }
    return landed;
}

/** A value returned from a function lands wherever the function's calls land. */
function returned(fn: ts.SignatureDeclaration, path: Path, flow: Flow, lands: (where: string) => string[]): string[] {
    const name = functionName(fn);
    if (name) {
        const uses = usesOf(name, flow);
        if (uses.length === 0) return lands('return');
        return uses.flatMap((use) => {
            if (ts.isCallExpression(use.parent) && use.parent.expression === use) return follow(use.parent, path, flow);
            if (ts.isJsxOpeningLikeElement(use.parent)) return lands('expression');
            return lands('return');
        });
    }

    const [child, parent] = climb(fn);
    if (parent && ts.isCallExpression(parent) && child !== parent.expression) {
        const callee = parent.expression;
        const method = ts.isPropertyAccessExpression(callee) ? callee.name.text : '';
        if (/^(map|flatMap)$/.test(method)) return follow(parent, ['#*', ...path], flow);
        if (/^(find|findLast|findIndex|filter|some|every|sort|toSorted|forEach)$/.test(method)) return [];
        return SILENT_CALLS.test(calleeText(parent)) ? [] : lands(`${calleeText(parent)}()`);
    }
    return follow(fn, path, flow);
}

/** Follows a value into the names a declaration, parameter or destructuring binds it to. */
function bind(name: ts.BindingName, path: Path, flow: Flow, unread: string[]): string[] {
    if (ts.isIdentifier(name)) {
        const uses = usesOf(name, flow);
        return uses.length === 0 ? unread : uses.flatMap((use) => follow(use, path, flow));
    }
    if (ts.isObjectBindingPattern(name)) {
        return name.elements.flatMap((element) => {
            if (element.dotDotDotToken) return bind(element.name, path, flow, unread);
            const key = element.propertyName ? propertyName(element.propertyName) : element.name.getText();
            return path.length > 0 && key === path[0] ? bind(element.name, path.slice(1), flow, unread) : [];
        });
    }
    return name.elements.flatMap((element, index) => {
        if (ts.isOmittedExpression(element)) return [];
        if (element.dotDotDotToken) return bind(element.name, path, flow, unread);
        return path.length > 0 && matches(path[0], `#${index}`) ? bind(element.name, path.slice(1), flow, unread) : [];
    });
}

function functionName(fn: ts.SignatureDeclaration): ts.Identifier | undefined {
    if (ts.isFunctionDeclaration(fn)) return fn.name;
    if (ts.isVariableDeclaration(fn.parent) && ts.isIdentifier(fn.parent.name)) return fn.parent.name;
    return undefined;
}

/** The function of the portal a callee names, if the check can see its body. */
function declaredFunction(callee: ts.Expression, checker: ts.TypeChecker): ts.SignatureDeclaration | undefined {
    if (!ts.isIdentifier(callee)) return undefined;
    const declaration = symbolOf(callee, checker)?.declarations?.[0];
    if (!declaration) return undefined;
    if (ts.isFunctionDeclaration(declaration)) return declaration.body ? declaration : undefined;
    const initializer = ts.isVariableDeclaration(declaration) ? declaration.initializer : undefined;
    return initializer && (ts.isArrowFunction(initializer) || ts.isFunctionExpression(initializer))
        ? initializer
        : undefined;
}

function usesOf(name: ts.Identifier, flow: Flow): ts.Identifier[] {
    const symbol = symbolOf(name, flow.checker);
    return (symbol && flow.reads.get(symbol)) ?? [];
}

function symbolOf(identifier: ts.Identifier, checker: ts.TypeChecker): ts.Symbol | undefined {
    const symbol =
        ts.isShorthandPropertyAssignment(identifier.parent) && identifier.parent.name === identifier
            ? checker.getShorthandAssignmentValueSymbol(identifier.parent)
            : checker.getSymbolAtLocation(identifier);
    return symbol && symbol.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(symbol) : symbol;
}

/** Every identifier in the sources that reads a value, grouped by the symbol it reads, across imports. */
function readsBySymbol(sources: ts.SourceFile[], checker: ts.TypeChecker): Map<ts.Symbol, ts.Identifier[]> {
    const reads = new Map<ts.Symbol, ts.Identifier[]>();
    const visit = (node: ts.Node) => {
        if (ts.isTypeNode(node)) return;
        if (ts.isIdentifier(node) && isRead(node)) {
            const symbol = symbolOf(node, checker);
            const list = symbol && reads.get(symbol);
            if (list) list.push(node);
            else if (symbol) reads.set(symbol, [node]);
        }
        ts.forEachChild(node, visit);
    };
    for (const source of sources) visit(source);
    return reads;
}

function isRead(identifier: ts.Identifier): boolean {
    const parent = identifier.parent;
    if (ts.isShorthandPropertyAssignment(parent)) return true;
    if (ts.isBindingElement(parent) && parent.propertyName === identifier) return false;
    if (ts.isQualifiedName(parent)) return false;
    if (ts.isPropertyAccessExpression(parent)) return parent.expression === identifier;
    if (ts.isBinaryExpression(parent) && parent.operatorToken.kind === ts.SyntaxKind.EqualsToken) {
        return parent.left !== identifier;
    }
    if ('name' in parent && parent.name === identifier) return false;
    return !ts.isImportSpecifier(parent) && !ts.isImportClause(parent) && !ts.isNamespaceImport(parent);
}
