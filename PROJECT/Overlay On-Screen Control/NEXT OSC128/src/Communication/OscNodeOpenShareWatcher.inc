#ifdef SHADOWPLAY_CBT1
static std::atomic<bool> g_backend_close_requested{false}, g_backend_watch_running{true};
static std::atomic<bool> g_backend_panel_requested{false}, g_specialist_panel_ack{false}, g_page_adopted{false};
static bool BackendOpenShare(HINTERNET connection, const std::wstring& token, bool close, bool& open, int known=-1, bool* watch=nullptr, bool adopt=false, bool* panel=nullptr, bool* enabled=nullptr) {
    auto req=WinHttpOpenRequest(connection,(close||adopt)?L"POST":L"GET",L"/Backend/v.1.0/OpenShare",
        nullptr,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,0);
    if (!req) return false;
    DWORD options=WINHTTP_DISABLE_REDIRECTS;
    WinHttpSetOption(req,WINHTTP_OPTION_DISABLE_FEATURE,&options,sizeof(options));
    std::wstring headers=L"Content-Type: application/json\r\nX-SPN-Overlay-Control: "+token+L"\r\n";
    const char* body=adopt?"{\"mode\":\"panel\"}":"{\"mode\":false}";
    if (!close && !adopt && known >= 0)
        headers = std::wstring(L"X-SPN-OpenShare-Wait: ")+(known ? L"open\r\n" : L"closed\r\n");
    else if (!close && !adopt)
        headers.clear();
    if (watch) *watch=false;
    if(panel) *panel=false;
    if(enabled) *enabled=true;
    const DWORD length=(close||adopt)?static_cast<DWORD>(strlen(body)):0;
    bool ok=WinHttpSendRequest(req,headers.empty()?WINHTTP_NO_ADDITIONAL_HEADERS:headers.c_str(),
        static_cast<DWORD>(headers.size()),(close||adopt)?const_cast<char*>(body):WINHTTP_NO_REQUEST_DATA,length,length,0)
        && WinHttpReceiveResponse(req,nullptr);
    DWORD code=0,size=sizeof(code);
    ok=ok&&WinHttpQueryHeaders(req,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_HEADER_NAME_BY_INDEX,&code,&size,WINHTTP_NO_HEADER_INDEX)&&code==200;
    if (ok&&!close&&!adopt) {
        if(enabled){
            wchar_t value[16]{};DWORD len=sizeof(value);
            *enabled=!(WinHttpQueryHeaders(req,WINHTTP_QUERY_CUSTOM,L"X-SPN-Overlay-Enabled",value,&len,WINHTTP_NO_HEADER_INDEX)&&wcscmp(value,L"false")==0);
        }
        if(panel) {
            wchar_t owner[16]{}; DWORD ownerSize=sizeof(owner);
            *panel=WinHttpQueryHeaders(req,WINHTTP_QUERY_CUSTOM,L"X-SPN-OpenShare-Owner",owner,&ownerSize,WINHTTP_NO_HEADER_INDEX)&&wcscmp(owner,L"panel")==0;
        }
        if (watch) {
            wchar_t version[8]{};
            DWORD size=sizeof(version);
            *watch=WinHttpQueryHeaders(req,WINHTTP_QUERY_CUSTOM,L"X-SPN-OpenShare-Watch",
                version,&size,WINHTTP_NO_HEADER_INDEX) && wcscmp(version,L"1")==0;
        }
        char bytes[12]{};DWORD used=0,count=0;
        do {
            if(!WinHttpReadData(req,bytes+used,sizeof(bytes)-used,&count)){ok=false;break;}
            used+=count;
        }while(count&&used<sizeof(bytes));
        std::string state(bytes,used);
        ok=ok&&(state=="open"||state=="closed");
        open=state=="open";
    }
    WinHttpCloseHandle(req);
    return ok;
}
static void WatchBackendOpenShare() {
    auto http=WinHttpOpen(L"ShadowPlay NEXT OSC",WINHTTP_ACCESS_TYPE_NO_PROXY,
        WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0);
    if(!http)return;
    WinHttpSetTimeouts(http,150,150,150,600);
    auto connection=WinHttpConnect(http,L"127.0.0.1",59015,0);
    if(!connection){WinHttpCloseHandle(http);return;}
    std::string raw,error;
    const auto file=std::filesystem::path(g_data.shared)/L"OverlayControl.token";
    std::wstring token;
    std::error_code ec;
    if(std::filesystem::file_size(file,ec)<=80&&osc::ReadConfigFile(file.wstring(),raw,error)){
        while(!raw.empty()&&(raw.back()=='\r'||raw.back()=='\n'))raw.pop_back();
        if(raw.size()==64&&std::all_of(raw.begin(),raw.end(),[](char c){
            return ('0'<=c&&c<='9')||('a'<=c&&c<='f');
        }))token.assign(raw.begin(),raw.end());
    }
    int lastPublished=-1, lastBackend=-1;
    bool lastService=true;
    ULONGLONG lostSince=0;
    while(g_backend_watch_running.load()){
        bool wanted=false, watchSupported=false, panel=false, enabled=true;
        if(g_backend_close_requested.exchange(false)&&!token.empty()){
            bool ignored=false;
            if(!BackendOpenShare(connection,token,true,ignored))
                Log("[state-sync] Backend did not acknowledge page close");
        }
        if(g_backend_panel_requested.exchange(false)&&g_specialist_panel_ack.load()&&!token.empty()){
            bool ignored=false;
            if(!BackendOpenShare(connection,token,false,ignored,-1,nullptr,true)){
                if(!g_backend_panel_requested.load()) g_specialist_panel_ack.store(false);
                Log("[state-sync] no live specialist panel intent to adopt");
            }
        }
        const bool reachable=BackendOpenShare(connection,token,false,wanted,lastBackend,&watchSupported,false,&panel,&enabled);
        int next=lastPublished;
        if(reachable){
            if(lostSince) Log("[state-sync] Backend state restored");
            lostSince=0;
            lastBackend=(enabled&&wanted)?1:0;
            next=lastBackend;
        } else {
            const auto now=GetTickCount64();
            if(!lostSince){
                lostSince=now;
                Log("[state-sync] Backend temporarily unavailable; keeping present input state");
            }
            // A failed read is not CLOSED. Only release locally after a
            // sustained loss so the desktop is never left with trapped input.
            if(now-lostSince>=1000 && lastPublished==1){
                next=0;
                Log("[state-sync] Backend unavailable for 1s; releasing local input");
            }
            lastBackend=-1; // handshake immediately after reconnection
            enabled=now-lostSince>=1000?true:lastService;
        }
        if(enabled!=lastService && g_hwnd){
            g_remote_overlay_enabled.store(enabled,std::memory_order_release);
            if(PostMessageW(g_hwnd,WM_OSC_SERVICE_GATE,enabled?1:0,0)) lastService=enabled;
        }
        if(next>=0&&next!=lastPublished&&g_hwnd&&PostMessageW(g_hwnd,WM_OSC_VIS,next,next==1&&panel?3:2))
            lastPublished=next;
        if(!reachable || !watchSupported) Sleep(100);
    }
    WinHttpCloseHandle(connection);
    WinHttpCloseHandle(http);
}
#endif
