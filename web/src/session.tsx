import { createContext, useContext } from "react";
import type { User } from "./api";

export const Me = createContext<User | null>(null);
export const useMe = () => useContext(Me);
