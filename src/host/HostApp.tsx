import { QueryClientProvider } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { AppShell } from "../app/AppShell";
import { createCoreScreens } from "../app/screens/CoreScreens";
import { assembleScreenContributions } from "../app/screens/assembleScreenContributions";
import { useCoreNavigation } from "../app/navigation/useCoreNavigation";
import { DeepLinkImportDialog } from "../components/deeplink/DeepLinkImportDialog";
import { LowDiskSpaceBanner } from "../components/system/LowDiskSpaceBanner";
import { AppLayout } from "../components/layout/AppLayout";
import { ThemeSync } from "../components/theme/ThemeSync";
import { MotionProvider } from "../components/motion/MotionPrimitives";
import { I18nProvider } from "../lib/i18n";
import { createQueryClient } from "../lib/query/queryClient";
import { modalityScreenById, readModalityVisibility, writeModalityVisibility, type ModalityVisibility } from "../lib/accountModalities";
import { CodexChannelsScreen } from "../screens/CodexChannelsScreen";
import { PluginsScreen } from "../screens/PluginsScreen";
import { useHostSettingsContributions } from "./settings";
const queryClient=createQueryClient();
const screenOrder=[...Object.values(modalityScreenById),"Dashboard","Batches","Providers","Imports","Targets","CryptoTools","OCR","Settings","ImageGen","Sessions","ClientSetup","Log","Insights","MCP","Skills","Plugins","Stats","RequestLog","Traffic","Suppliers","Gateway","About"];
export function HostApp(){
  const [modalityVisibility,setModalityVisibility]=useState<ModalityVisibility>(readModalityVisibility);
  const nav=useCoreNavigation({initialScreen:"Suppliers",accountsScreen:"Suppliers",screenOrder,modalityVisibility,imageGenerationEnabled:true});
  const settingsContributions=useHostSettingsContributions();
  useEffect(()=>{writeModalityVisibility(modalityVisibility);},[modalityVisibility]);
  const core=createCoreScreens({navigation:nav,imageGenerationEnabled:true,includeSuppliers:true,settingsProps:{contributions:settingsContributions,onOpenFeature:nav.navigate,modalityVisibility,onModalityVisibilityChange:(modality,visible)=>setModalityVisibility(current=>({...current,[modality]:visible}))},
    renderAccounts:modality=><CodexChannelsScreen imageGenerationEnabled hideSegmentTabs={modality!==undefined} modality={modality} onOpenImageStudio={()=>nav.navigate("ImageGen")} onOpenClientSetup={(platform,clientKey)=>nav.openClientSetup({platform,clientKey})} onOpenSessions={nav.openSessions} onPoolScopeFocusConsumed={nav.handlePoolScopeFocusConsumed} onProviderFilterFocusConsumed={nav.handleProviderFilterFocusConsumed} poolScopeFocus={nav.poolScopeFocus} providerFilterFocus={nav.accountProviderFocus} sidebarCollapsed={nav.sidebarCollapsed}/>,
  });
  const assembled=assembleScreenContributions(core,[{
    id: "host:Plugins", route: "Plugins", mount: "while-active", access: { allowed: true },
    render: () => <PluginsScreen onOpenProvider={nav.openAccountsWithProvider} />,
  }]);
  return <QueryClientProvider client={queryClient}><I18nProvider><ThemeSync/><MotionProvider>
    <DeepLinkImportDialog onImported={nav.handleDeepLinkImported}/><LowDiskSpaceBanner/>
    {assembled.issues.length>0 && <p role="alert">Invalid application extensions</p>}
    <AppShell activeScreen={nav.screen} screens={assembled.screens} navigationDirection={nav.navigationDirection} onFallback={nav.replaceScreen}
      renderUnknown={route=><div className="rounded-2xl border border-stone-200 bg-white/80 p-5 text-sm text-stone-500 shadow-sm">{route}</div>}
      renderPersistent={(_entry,_active,content)=>content}
      renderFrame={content=><AppLayout activeScreen={nav.screen} onNavigate={nav.navigate} onToggleSidebar={nav.toggleSidebar} sidebarCollapsed={nav.sidebarCollapsed}>{content}</AppLayout>}/>
  </MotionProvider></I18nProvider></QueryClientProvider>;
}
