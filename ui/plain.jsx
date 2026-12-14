export const Globe = () => null;
export const Title = ({ text }) => text;
export const Loads = ({ cpu, gpu, ram }) => (
  <p>
    CPU {cpu}% · GPU {gpu}% · RAM {ram}%
  </p>
);
