import { screen } from "@testing-library/react";

export const playOrStopShown = () => screen.getByRole("button", { name: /^(Play|Stop)$/ }).firstChild?.textContent;
