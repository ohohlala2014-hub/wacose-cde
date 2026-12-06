import { useEffect, useState } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { api, type User } from "./api";
import Header from "./components/Header";
import Login from "./pages/Login";
import Projects from "./pages/Projects";
import ProjectPage from "./pages/ProjectPage";
import { Me } from "./session";

export default function App() {
  const [user, setUser] = useState<User | null | undefined>(undefined);
  useEffect(() => {
    api.me().then(setUser).catch(() => setUser(null));
  }, []);
  if (user === undefined) return null;
  if (user === null) return <Login onLogin={setUser} />;
  return (
    <Me.Provider value={user}>
    <BrowserRouter>
      <Header user={user} onLogout={() => api.logout().finally(() => setUser(null))} />
      <Routes>
        <Route path="/" element={<Projects />} />
        <Route path="/projects/:id" element={<ProjectPage />} />
        <Route path="*" element={<Navigate to="/" />} />
      </Routes>
    </BrowserRouter>
    </Me.Provider>
  );
}
