import { PlateHeader } from '@/components/plate';
import { LeafletMap, MapZoomHint } from '@/components/portal/leaflet-map';
import { MeetupPopup } from '@/components/portal/meetup-popup';
import { RegionChooser } from '@/components/portal/region-chooser';
import { PublicPage } from '@/layouts/public-page';
import type { MeetupsMapProps } from '@/types/pages/meetups';

const titles = { country: 'Karte', world: 'Welt-Karte', region: 'Karte' } as const;

/** `meetups.map`, `meetups.map-world` and `meetups.map-region`: the map template, full width of Main. */
export default function MeetupsMap({ seo, scope, center, zoom, regionChooser, meetups }: MeetupsMapProps) {
    return (
        <PublicPage seo={seo} width="wide">
            <PlateHeader
                domain="map"
                title={titles[scope]}
                description={
                    <>
                        <span className="font-semibold text-ink tabular-nums">{meetups.length}</span>{' '}
                        {meetups.length === 1 ? 'Meetup auf der Karte' : 'Meetups auf der Karte'} · <MapZoomHint />
                    </>
                }
            />
            <RegionChooser chooser={regionChooser} className="md:w-64" />
            <LeafletMap
                label="Karte der Meetups"
                center={center}
                zoom={zoom}
                fit
                className="h-[70vh] min-h-80 lg:h-[80vh]"
                markers={meetups.map((meetup) => ({
                    id: meetup.id,
                    latitude: meetup.latitude,
                    longitude: meetup.longitude,
                    title: meetup.name,
                    muted: !meetup.is_active,
                    popup: <MeetupPopup meetup={meetup} />,
                }))}
            />
        </PublicPage>
    );
}
