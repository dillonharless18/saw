import { screen, within } from "@testing-library/react";

export const overviewOf = (track: string) => within(screen.getByRole("list", { name: `${track}: clips` }));

export const overviewBlock = (track: string, clip: string) => overviewOf(track).getByRole("button", { name: new RegExp(`^${clip},`) });
