export interface DemoDoc {
  name: string;
  title: string;
  text: string;
  blurb?: string;
}

export function GalleryPicker(_: { docs: DemoDoc[]; onOpen: (d: DemoDoc) => void }) {
  return null;
}
