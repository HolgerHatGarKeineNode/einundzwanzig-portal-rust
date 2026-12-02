import { Head } from '@inertiajs/react';

import type { SeoProps } from '@/types/pages/shared';

/**
 * The head ralphjsmit/laravel-seo printed, tag for tag, from the server-computed `seo` prop. `head-key` lets Inertia
 * replace each tag on a visit instead of stacking a second copy.
 */
export function SeoHead({ seo }: { seo: SeoProps }) {
    return (
        <Head>
            <title>{seo.title}</title>
            <meta head-key="description" name="description" content={seo.description} />
            <meta head-key="author" name="author" content={seo.author} />
            <meta head-key="robots" name="robots" content={seo.robots} />
            <link head-key="canonical" rel="canonical" href={seo.canonical} />
            <meta head-key="og:title" property="og:title" content={seo.title} />
            <meta head-key="og:description" property="og:description" content={seo.description} />
            <meta head-key="og:locale" property="og:locale" content={seo.locale} />
            <meta head-key="og:image" property="og:image" content={seo.image} />
            {seo.imageWidth ? (
                <meta head-key="og:image:width" property="og:image:width" content={String(seo.imageWidth)} />
            ) : null}
            {seo.imageHeight ? (
                <meta head-key="og:image:height" property="og:image:height" content={String(seo.imageHeight)} />
            ) : null}
            <meta head-key="og:url" property="og:url" content={seo.url} />
            <meta head-key="og:site_name" property="og:site_name" content={seo.siteName} />
            <meta head-key="og:type" property="og:type" content={seo.type} />
            <meta head-key="twitter:card" name="twitter:card" content={seo.twitterCard} />
            <meta head-key="twitter:title" name="twitter:title" content={seo.title} />
            <meta head-key="twitter:description" name="twitter:description" content={seo.description} />
            <meta head-key="twitter:site" name="twitter:site" content={`@${seo.twitterSite}`} />
            <meta head-key="twitter:image" name="twitter:image" content={seo.image} />
            {seo.imageWidth ? (
                <meta head-key="twitter:image:width" name="twitter:image:width" content={String(seo.imageWidth)} />
            ) : null}
            {seo.imageHeight ? (
                <meta head-key="twitter:image:height" name="twitter:image:height" content={String(seo.imageHeight)} />
            ) : null}
            <link head-key="icon" rel="icon" href="/favicon.ico" />
        </Head>
    );
}
