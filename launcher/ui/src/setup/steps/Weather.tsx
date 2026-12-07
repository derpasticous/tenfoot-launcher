// Step 4: the weather place, picked from lists (country, then town). No
// typing. The daemon fetches the town list from the geocoding service.

import { useEffect, useState } from "react";
import { Button, Status, StepFrame, useBack, useWizard } from "../frame";
import type { Country, Place } from "../../core/protocol";

export function Weather() {
  const w = useWizard();
  const { api } = w;
  const [countries, setCountries] = useState<Country[] | null>(null);
  const [country, setCountry] = useState<Country | null>(null);
  const [places, setPlaces] = useState<Place[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const chosen = w.progress.weather;

  useEffect(() => {
    api.call({ kind: "weatherCountries" }).then(setCountries, () => setError("The list of countries did not load."));
  }, [api]);

  useEffect(() => {
    if (!country) return;
    api
      .call({ kind: "weatherPlaces", country: country.code })
      .then(setPlaces, () => setError("The list of towns did not load. Check the internet connection."));
  }, [api, country]);

  // Back from the town list goes to the country list.
  useBack(country !== null, () => setCountry(null));

  const openCountry = (c: Country) => {
    setPlaces(null);
    setCountry(c);
  };

  const choose = (place: Place) => {
    void api.call({ kind: "setWeatherPlace", place });
    w.update((p) => ({ ...p, weather: place }));
    setCountry(null);
  };

  return (
    <StepFrame
      step="weather"
      canNext={chosen !== null && country === null}
      intro={<p>Choose the town nearest to you. The home screen shows its weather.</p>}
    >
      {chosen && country === null && <Status tone="good">{`Weather for ${chosen.name}, ${chosen.region}.`}</Status>}
      {error && <Status tone="warning">{error}</Status>}
      {country === null ? (
        <>
          <h2 className="setup-heading">{chosen ? "Choose a different country" : "Choose your country"}</h2>
          {countries === null && !error && <Status>Loading…</Status>}
          <div className="setup-grid">
            {(countries ?? []).map((c, i) => (
              <Button
                key={c.code}
                id={`country-${c.code}`}
                variant="choice"
                initialFocus={i === 0}
                onSelect={() => openCountry(c)}
              >
                {c.name}
              </Button>
            ))}
          </div>
        </>
      ) : (
        <>
          <h2 className="setup-heading">Choose your town in {country.name}</h2>
          {places === null && !error && <Status>Loading towns…</Status>}
          <div className="setup-grid">
            {(places ?? []).map((p, i) => (
              <Button
                initialFocus={i === 0}
                key={`${p.name}-${p.region}`}
                id={`place-${p.name}-${p.region}`}
                variant="choice"
                pressed={chosen?.name === p.name && chosen.region === p.region}
                onSelect={() => choose(p)}
              >
                <span className="setup-choice__name">{p.name}</span>
                <span className="setup-choice__detail">{p.region}</span>
              </Button>
            ))}
          </div>
          <Button id="weather-countries" yieldFocus onSelect={() => setCountry(null)}>
            Back to countries
          </Button>
        </>
      )}
    </StepFrame>
  );
}
