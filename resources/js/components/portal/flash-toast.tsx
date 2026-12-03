import { toast } from '@fluxui-dev/react';
import { usePage } from '@inertiajs/react';
import { useEffect } from 'react';

/** The old `Flux::toast(...)` after a save: a flashed `toast` string, shown once. */
export function FlashToast() {
    const { toast: message } = usePage().flash;

    useEffect(() => {
        if (typeof message === 'string') toast({ text: message, variant: 'success' });
    }, [message]);

    return null;
}
