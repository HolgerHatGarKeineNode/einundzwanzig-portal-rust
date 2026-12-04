/**
 * Lists the translation keys the frontend uses, for `lang/frontend-keys.json`: the server shares exactly these lines
 * with every page (`src/localization/frontend.rs`). `npm run i18n:keys` rewrites the file; `translation.test.ts`
 * fails while it is stale. A key must be a string literal at the call, so the list can be read off the source.
 *
 * Runs under plain Node (type stripping), so it imports nothing through the `@/` alias.
 */
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

import ts from 'typescript';

export type FrontendKeys = { keys: string[]; choiceKeys: string[] };

export const ROOT = fileURLToPath(new URL('../../..', import.meta.url));
export const MANIFEST = join(ROOT, 'lang/frontend-keys.json');

/** Every `t('…')` and `tChoice('…')` key under `resources/js`, sorted; a call without a literal key throws. */
export function collectKeys(dir = join(ROOT, 'resources/js')): FrontendKeys {
    const keys = new Set<string>();
    const choiceKeys = new Set<string>();
    const dynamic: string[] = [];

    for (const file of sourceFiles(dir)) {
        const source = ts.createSourceFile(file, readFileSync(file, 'utf8'), ts.ScriptTarget.Latest, true);
        const visit = (node: ts.Node) => {
            if (ts.isCallExpression(node) && ts.isIdentifier(node.expression)) {
                const name = node.expression.text;
                if (name === 't' || name === 'tChoice') {
                    const [first] = node.arguments;
                    if (first !== undefined && ts.isStringLiteralLike(first)) {
                        (name === 't' ? keys : choiceKeys).add(first.text);
                    } else {
                        const { line } = source.getLineAndCharacterOfPosition(node.getStart());
                        dynamic.push(`${relative(ROOT, file)}:${line + 1}`);
                    }
                }
            }
            ts.forEachChild(node, visit);
        };
        visit(source);
    }

    if (dynamic.length > 0) {
        throw new Error(`Translation keys must be string literals: ${dynamic.join(', ')}`);
    }

    return { keys: [...keys].sort(), choiceKeys: [...choiceKeys].sort() };
}

export function manifestJson(keys: FrontendKeys): string {
    return `${JSON.stringify(keys, null, 4)}\n`;
}

/** The frontend source files under `dir`, without tests. */
export function sourceFiles(dir: string): string[] {
    return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
        const path = join(dir, entry.name);
        if (entry.isDirectory()) return sourceFiles(path);
        return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : [];
    });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
    writeFileSync(MANIFEST, manifestJson(collectKeys()));
}
