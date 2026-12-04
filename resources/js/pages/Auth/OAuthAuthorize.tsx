import { Button, Heading, Text } from '@fluxui-dev/react';
import { LoadingIcon, ShieldCheckIcon, XMarkIcon } from '@fluxui-dev/react/icons';
import { Head } from '@inertiajs/react';
import { type FormEvent, useRef, useState } from 'react';

import { AuthShell } from '@/layouts/auth-shell';
import type { OAuthAuthorizeProps } from '@/types/pages/auth';

/** The page's script: once redirected to the client, or after five seconds, the popup closes itself. */
function closeAfterRedirect() {
    window.setTimeout(() => {
        const check = window.setInterval(() => {
            const { href, search } = window.location;
            if (!href.includes('/oauth/authorize') || search.includes('code=') || search.includes('error=')) {
                window.clearInterval(check);
                window.close();
            }
        }, 100);
        window.setTimeout(() => {
            window.clearInterval(check);
            window.close();
        }, 5000);
    }, 200);
}

/**
 * `mcp/authorize.blade.php`, Passport's consent page for an MCP client. Both answers are plain form posts, not Inertia
 * visits: approving redirects to the client's callback on another site.
 */
export default function OAuthAuthorize({
    client,
    userEmail,
    scopes,
    authToken,
    csrfToken,
    action,
}: OAuthAuthorizeProps) {
    const [authorizing, setAuthorizing] = useState(false);
    // A ref as well as state: a second click can arrive before React re-renders the disabled button.
    const submitted = useRef(false);

    const authorize = (event: FormEvent<HTMLFormElement>) => {
        if (submitted.current) {
            event.preventDefault();
            return;
        }
        submitted.current = true;
        setAuthorizing(true);
        closeAfterRedirect();
    };
    const cancel = () => window.setTimeout(() => window.close(), 200);

    const hidden = (
        <>
            <input type="hidden" name="_token" value={csrfToken} />
            <input type="hidden" name="state" value="" />
            <input type="hidden" name="client_id" value={client.id} />
            <input type="hidden" name="auth_token" value={authToken} />
        </>
    );

    return (
        <AuthShell>
            <Head title="Authorize Application — EINUNDZWANZIG" />
            <ShieldCheckIcon className="mx-auto size-12 text-accent-content" aria-hidden="true" />
            <Heading level={1} size="xl" className="text-center font-display text-2xl font-bold tracking-display">
                Authorize {client.name}
            </Heading>
            <Text className="text-center">
                This application will be able to:
                <br />
                Use available MCP functionality.
            </Text>
            <div className="flex flex-col gap-1">
                <Text size="sm">Logged in as:</Text>
                <Text variant="strong" className="break-all">
                    {userEmail}
                </Text>
            </div>
            {scopes.length > 0 && (
                <div className="flex flex-col gap-1">
                    <Text size="sm">Permissions:</Text>
                    <ul className="list-inside list-disc">
                        {scopes.map((scope) => (
                            <li key={scope.id}>
                                <Text inline>{scope.description}</Text>
                            </li>
                        ))}
                    </ul>
                </div>
            )}
            <div className="flex gap-3">
                <form method="post" action={action} className="flex-1" onSubmit={cancel}>
                    {hidden}
                    <input type="hidden" name="_method" value="DELETE" />
                    <Button type="submit" icon={XMarkIcon} className="w-full">
                        Cancel
                    </Button>
                </form>
                <form method="post" action={action} className="flex-1" onSubmit={authorize}>
                    {hidden}
                    {/*
                     * Not Flux's `loading`: it fades the label out behind the spinner, so "Authorizing..." was never
                     * seen. The old page shows the spinner beside the label; `loading={false}` keeps Flux from
                     * following a form's processing state on its own. `aria-disabled`, not `disabled`: a disabled button
                     * drops keyboard focus to the body mid-submit; the ref in `authorize` keeps it to one POST. The
                     * status region exists from the start, so the busy label is announced when it appears.
                     */}
                    <Button
                        type="submit"
                        variant="primary"
                        icon={authorizing ? LoadingIcon : undefined}
                        loading={false}
                        aria-disabled={authorizing || undefined}
                        aria-busy={authorizing || undefined}
                        className="w-full aria-disabled:cursor-wait"
                    >
                        {authorizing ? 'Authorizing...' : 'Authorize'}
                    </Button>
                    <span role="status" className="sr-only">
                        {authorizing ? 'Authorizing...' : ''}
                    </span>
                </form>
            </div>
        </AuthShell>
    );
}
