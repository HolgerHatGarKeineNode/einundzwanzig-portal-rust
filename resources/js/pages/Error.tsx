import { ErrorShell } from '@/layouts/error-shell';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return <ErrorShell status={error.status} message={error.message} />;
}
