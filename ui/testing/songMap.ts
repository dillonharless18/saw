import { screen, within } from "@testing-library/react";

export const theSongMap = () => screen.getByRole("region", { name: "Song map" });

export const songMapShown = () => screen.queryByRole("region", { name: "Song map" }) !== null;

export const laneOf = (track: string) => within(theSongMap()).getByRole("list", { name: `${track}: clips` });

export const mapBlock = (track: string, clip: string) => within(laneOf(track)).getByRole("button", { name: new RegExp(`^${clip},`) });

export const rowOf = (track: string) => laneOf(track).closest("li") as HTMLElement;
