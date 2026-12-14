import { screen } from "@testing-library/react";

export const proposalBar = () => screen.getByRole("region", { name: "Proposal" });
