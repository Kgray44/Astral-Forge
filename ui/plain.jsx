export const Globe = () => null;
export const Title = ({ text }) => text;
export const ParticleBar = ({ value }) => (
  <div className="stillBar"><div style={{ height: value + "%" }} /></div>
);
export const Loads = ({ cpu, gpu, ram }) => (
  <p>
    CPU {cpu}% · GPU {gpu}% · RAM {ram}%
  </p>
);
