declare module "motion-kit" {
  export function Title(props: { text: string }): React.ReactNode;
  export function Loads(props: {
    cpu: number;
    gpu: number;
    ram: number;
  }): React.ReactNode;
}
declare module "*.css";
declare module "@fontsource-variable/space-grotesk";
