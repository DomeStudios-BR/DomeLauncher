import dadosSkins from "./skinsPadrao.json";

export interface SkinPadrao {
  name: string;
  variant: "classic" | "slim";
  textureUrl: string;
}

export const SKINS_PADRAO: SkinPadrao[] = dadosSkins.map((skin) => ({
  ...skin,
  variant: skin.variant === "slim" ? "slim" : "classic",
}));
