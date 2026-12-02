import {
    Badge,
    Button,
    Callout,
    Card,
    Checkbox,
    Input,
    Link as FluxLink,
    Radio,
    Select,
    Switch,
    Text,
    Textarea,
} from '@fluxui-dev/react';
import { CalendarDateRangeIcon, MapPinIcon } from '@fluxui-dev/react/icons';

import { Accordion } from '@/components/flux-gaps/accordion';
import { Combobox } from '@/components/flux-gaps/combobox';
import { Fieldset, Legend } from '@/components/flux-gaps/fieldset';
import { FileUpload } from '@/components/flux-gaps/file-upload';
import { Pillbox } from '@/components/flux-gaps/pillbox';
import { Popover } from '@/components/flux-gaps/popover';
import { Tab, Tabs } from '@/components/flux-gaps/tabs';

import { Section } from './section';

export function Components() {
    return (
        <Section id="komponenten" title="Flux im Thema">
            <div className="grid gap-6 lg:grid-cols-2">
                <Card size="sm" className="flex flex-col gap-4">
                    <div className="flex flex-wrap gap-2">
                        <Button variant="primary">Termin anlegen</Button>
                        <Button variant="filled">Speichern</Button>
                        <Button>Abbrechen</Button>
                        <Button variant="ghost">Mehr</Button>
                        <Button variant="danger">Löschen</Button>
                    </div>
                    <div className="flex flex-wrap gap-2">
                        <Badge color="orange">Nächster Termin</Badge>
                        <Badge color="green">Bestätigt</Badge>
                        <Badge color="sky">Entwurf</Badge>
                        <Badge color="red">Abgesagt</Badge>
                        <Badge>Archiv</Badge>
                    </div>
                    <div className="flex flex-wrap gap-2">
                        <span className="rounded-md bg-success-soft px-2 py-1 text-sm text-success">Erfolg</span>
                        <span className="rounded-md bg-warn-soft px-2 py-1 text-sm text-warn">Warnung</span>
                        <span className="rounded-md bg-danger-soft px-2 py-1 text-sm text-danger">Fehler</span>
                    </div>
                    <Callout icon={MapPinIcon} heading="Standort teilen">
                        <Callout.Text>Mit deinem Standort zeigen wir die Meetups in deiner Nähe zuerst.</Callout.Text>
                    </Callout>
                </Card>
                <Card size="sm" className="flex flex-col gap-4">
                    <Input label="Stadt" description="Wo findet das Meetup statt?" placeholder="z. B. Leipzig" />
                    <Select label="Land" placeholder="Land wählen">
                        <Select.Option value="de">Deutschland</Select.Option>
                        <Select.Option value="at">Österreich</Select.Option>
                        <Select.Option value="ch">Schweiz</Select.Option>
                    </Select>
                    <Textarea label="Beschreibung" rows={3} placeholder="Worum geht es beim Treffen?" />
                    <Radio.Group label="Turnus" defaultValue="monthly">
                        <Radio value="monthly" label="Monatlich" />
                        <Radio value="weekly" label="Wöchentlich" />
                    </Radio.Group>
                    <Switch label="Öffentlich sichtbar" defaultChecked />
                    <Switch label="Kommentare erlauben" />
                    <Checkbox label="Nostr-Event veröffentlichen" />
                    <Checkbox label="Erinnerung senden" defaultChecked />
                    <Text size="lg">
                        Fließtext mit einem <FluxLink href="#farben">Verweis</FluxLink> im Akzent.
                    </Text>
                </Card>
            </div>
        </Section>
    );
}

const cities = ['Berlin', 'Dresden', 'Hamburg', 'Kassel', 'Leipzig', 'München', 'Wien', 'Zürich'];
const tags = ['Lightning', 'Nostr', 'Self-Custody', 'Mining', 'Einsteiger', 'Node'];

/** The primitives the old views use and Flux React lacks, each built thin on Base UI or native HTML. */
export function Gaps() {
    return (
        <Section id="luecken" title="Was Flux noch nicht hat">
            <Text size="lg" className="max-w-prose text-ink-muted">
                Acht Bausteine der alten Ansichten fehlen in Flux React. Datum und Uhrzeit sind Flux-Eingaben mit
                nativem Picker, der Rest ist ein dünner Baustein auf Base UI mit Flux’ eigenen Namen.
            </Text>
            <Card size="sm" className="flex flex-col gap-6">
                <Fieldset className="flex flex-col gap-6">
                    <Legend>Grundlegende Informationen</Legend>
                    <div className="grid gap-6 lg:grid-cols-2">
                        <Combobox
                            label="Stadt"
                            placeholder="Stadt suchen"
                            description="Tippe, um die Liste zu filtern."
                        >
                            {cities.map((city) => (
                                <Combobox.Option key={city} value={city.toLowerCase()}>
                                    {city}
                                </Combobox.Option>
                            ))}
                        </Combobox>
                        <Pillbox label="Tags" placeholder="Tags wählen" defaultValue={['nostr']}>
                            {tags.map((tag) => (
                                <Pillbox.Option key={tag} value={tag.toLowerCase()}>
                                    {tag}
                                </Pillbox.Option>
                            ))}
                        </Pillbox>
                        <Input type="date" label="Datum" description="An welchem Tag findet das Event statt?" />
                        <div className="grid grid-cols-2 gap-4">
                            <Input type="time" label="Startzeit" />
                            <Input type="time" label="Endzeit" />
                        </div>
                    </div>
                    <FileUpload label="Logo" accept="image/*" text="JPG, PNG oder SVG" />
                </Fieldset>
            </Card>
            <div className="grid gap-6 lg:grid-cols-2">
                <Card size="sm">
                    <Tab.Group defaultValue="pending">
                        <Tabs aria-label="Moderation">
                            <Tab name="pending">Vorschläge (3)</Tab>
                            <Tab name="vocabulary">Vokabular (42)</Tab>
                        </Tabs>
                        <Tab.Panel name="pending">
                            <Text size="lg">Drei Tags warten auf eine Entscheidung.</Text>
                        </Tab.Panel>
                        <Tab.Panel name="vocabulary">
                            <Text size="lg">Das freigegebene Vokabular.</Text>
                        </Tab.Panel>
                    </Tab.Group>
                </Card>
                <Card size="sm" className="flex flex-col gap-4">
                    <Accordion>
                        <Accordion.Item heading="Lightning-Login anzeigen">
                            <Text size="lg">Scanne den Code mit deiner Lightning-Wallet.</Text>
                        </Accordion.Item>
                        <Accordion.Item heading="Sprache wählen">
                            <Text size="lg">Deutsch, English, Español …</Text>
                        </Accordion.Item>
                    </Accordion>
                    <Popover>
                        <Button icon={CalendarDateRangeIcon} className="min-h-11 self-start">
                            Kalender abonnieren
                        </Button>
                        <Popover.Panel
                            aria-label="Kalender abonnieren"
                            className="flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-4"
                        >
                            <Text size="lg">Wähle Land und Region, dann kopiere den Link in deine Kalender-App.</Text>
                            <Button variant="primary">Link kopieren</Button>
                        </Popover.Panel>
                    </Popover>
                </Card>
            </div>
        </Section>
    );
}
