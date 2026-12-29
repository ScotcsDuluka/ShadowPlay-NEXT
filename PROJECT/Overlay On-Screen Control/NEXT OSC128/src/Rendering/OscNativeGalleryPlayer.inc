// Native Media Foundation player surface, Desktop only. The CEF Gallery owns UI/control state.
struct OscNativeGalleryState {
    int32_t status; uint32_t ready,width,height;
    double duration,position; float volume; uint32_t muted; uint64_t firstReadyMs;
};
static_assert(sizeof(OscNativeGalleryState)==48);
struct OscNativeGalleryHole {int32_t x,y,w,h;};
struct OscNativeGalleryApi {
    HMODULE module=nullptr;
    using Open=int(WINAPI*)(intptr_t,const wchar_t*,uint32_t,int,int,int,int,uint32_t,uint32_t,float);
    using State=int(WINAPI*)(OscNativeGalleryState*);
    using Control=int(WINAPI*)(uint32_t,double);
    using Rect=int(WINAPI*)(int,int,int,int,uint32_t);
    using Close=void(WINAPI*)();
    using Holes=int(WINAPI*)(const OscNativeGalleryHole*,uint32_t);
    Open open=nullptr; State state=nullptr; Control control=nullptr; Rect rect=nullptr; Close close=nullptr; Holes holes=nullptr;
    bool load(){
        if(module)return open&&state&&control&&rect&&close;
        wchar_t path[32768]{};DWORD length=GetModuleFileNameW(nullptr,path,static_cast<DWORD>(std::size(path)));
        if(!length||length>=std::size(path))return false;
        auto dll=std::filesystem::path(path).parent_path()/L"NEXT Gallery Player.dll";
        module=LoadLibraryExW(dll.c_str(),nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);
        if(!module)return false;
        open=reinterpret_cast<Open>(GetProcAddress(module,"next_gallery_open"));
        state=reinterpret_cast<State>(GetProcAddress(module,"next_gallery_state"));
        control=reinterpret_cast<Control>(GetProcAddress(module,"next_gallery_control"));
        rect=reinterpret_cast<Rect>(GetProcAddress(module,"next_gallery_rect"));
        close=reinterpret_cast<Close>(GetProcAddress(module,"next_gallery_close"));
        holes=reinterpret_cast<Holes>(GetProcAddress(module,"next_gallery_holes"));
        return open&&state&&control&&rect&&close;
    }
};
static OscNativeGalleryApi g_native_gallery;
static std::string g_native_gallery_session;
static std::atomic<bool> g_native_gallery_active{false};
static void OscNativeGalleryCloseOnUi() {
    if(g_native_gallery.close)g_native_gallery.close();
    g_native_gallery_session.clear();
    g_native_gallery_active.store(false,std::memory_order_release);
}
class OscNativeGalleryCloseTask : public CefTask {
public: void Execute() override {if(!g_native_gallery_active.load(std::memory_order_acquire))OscNativeGalleryCloseOnUi();}
private: IMPLEMENT_REFCOUNTING(OscNativeGalleryCloseTask);
};
static void OscCloseNativeGallery() {
    if(!g_native_gallery_active.exchange(false,std::memory_order_acq_rel))return;
    if(CefCurrentlyOn(TID_UI))OscNativeGalleryCloseOnUi();
    else CefPostTask(TID_UI,new OscNativeGalleryCloseTask());
}
static double OscNativeGalleryNumber(CefRefPtr<CefDictionaryValue> d,const char* key) {
    return d->GetType(key)==VTYPE_INT?static_cast<double>(d->GetInt(key)):d->GetDouble(key);
}
static bool OscNativeGalleryBounds(CefRefPtr<CefDictionaryValue> d,RECT& out) {
    RECT client{};if(!g_hwnd||!GetClientRect(g_hwnd,&client))return false;
    double vw=OscNativeGalleryNumber(d,"viewportWidth"),vh=OscNativeGalleryNumber(d,"viewportHeight");
    double x=OscNativeGalleryNumber(d,"x"),y=OscNativeGalleryNumber(d,"y"),w=OscNativeGalleryNumber(d,"width"),h=OscNativeGalleryNumber(d,"height");
    if(!std::isfinite(vw)||!std::isfinite(vh)||!std::isfinite(x)||!std::isfinite(y)||!std::isfinite(w)||!std::isfinite(h)||vw<=0||vh<=0||w<=0||h<=0)return false;
    double sx=(client.right-client.left)/vw,sy=(client.bottom-client.top)/vh;
    out={std::clamp(static_cast<LONG>(std::round(x*sx)),0L,client.right),std::clamp(static_cast<LONG>(std::round(y*sy)),0L,client.bottom),
         std::clamp(static_cast<LONG>(std::round((x+w)*sx)),0L,client.right),std::clamp(static_cast<LONG>(std::round((y+h)*sy)),0L,client.bottom)};
    return out.right>out.left&&out.bottom>out.top;
}
static void OscNativeGalleryUpdateHoles(CefRefPtr<CefDictionaryValue> d,const RECT& bounds) {
    if(!g_native_gallery.holes)return;
    auto list=d->GetList("holes");std::vector<OscNativeGalleryHole> holes;
    RECT client{};GetClientRect(g_hwnd,&client);
    double vw=OscNativeGalleryNumber(d,"viewportWidth"),vh=OscNativeGalleryNumber(d,"viewportHeight");if(vw<=0||vh<=0)return;
    double sx=client.right/vw,sy=client.bottom/vh;
    if(list)for(size_t n=0;n<list->GetSize()&&n<32;++n){auto h=list->GetDictionary(n);if(!h)continue;double x=OscNativeGalleryNumber(h,"x"),y=OscNativeGalleryNumber(h,"y"),w=OscNativeGalleryNumber(h,"width"),height=OscNativeGalleryNumber(h,"height");if(!std::isfinite(x)||!std::isfinite(y)||!std::isfinite(w)||!std::isfinite(height)||w<=0||height<=0)continue;
      holes.push_back({static_cast<int>(std::round(x*sx))-bounds.left,static_cast<int>(std::round(y*sy))-bounds.top,static_cast<int>(std::round(w*sx)),static_cast<int>(std::round(height*sy))});}
    g_native_gallery.holes(holes.empty()?nullptr:holes.data(),static_cast<uint32_t>(holes.size()));
}
static std::string OscNativeGalleryReply(bool ok,int hr=0,const OscNativeGalleryState* s=nullptr,const char* error=nullptr) {
    auto d=CefDictionaryValue::Create();d->SetBool("ok",ok);d->SetInt("hresult",hr);
    if(error)d->SetString("error",error);
    if(s){d->SetInt("status",s->status);d->SetBool("ready",s->ready!=0);d->SetInt("width",static_cast<int>(s->width));d->SetInt("height",static_cast<int>(s->height));d->SetDouble("duration",s->duration);d->SetDouble("position",s->position);d->SetDouble("volume",s->volume);d->SetBool("muted",s->muted!=0);d->SetDouble("firstReadyMs",static_cast<double>(s->firstReadyMs));}
    auto v=CefValue::Create();v->SetDictionary(d);return CefWriteJSON(v,JSON_WRITER_DEFAULT);
}
static std::string OscHandleNativeGalleryQuery(CefRefPtr<CefDictionaryValue> d) {
    if(!CefCurrentlyOn(TID_UI))return OscNativeGalleryReply(false,0,nullptr,"CEF UI thread required");
    std::string op=d->GetString("op").ToString(),session=d->GetString("session").ToString();
    if(session.empty()||session.size()>128)return OscNativeGalleryReply(false,0,nullptr,"invalid session");
    if(op=="capability")return OscNativeGalleryReply(!g_game_focused.load(std::memory_order_acquire)&&g_native_gallery.load());
    if(op=="open"){
        if(g_game_focused.load(std::memory_order_acquire)||!g_hwnd||!g_native_gallery.load())
            return OscNativeGalleryReply(false,0,nullptr,"native Gallery Desktop surface unavailable");
        RECT r{};if(!OscNativeGalleryBounds(d,r))return OscNativeGalleryReply(false,0,nullptr,"invalid media rectangle");
        auto path=d->GetString("file").ToWString();if(path.empty()||path.size()>32767)return OscNativeGalleryReply(false,0,nullptr,"invalid Gallery file");
        OscNativeGalleryCloseOnUi();
        double volume=OscNativeGalleryNumber(d,"volume");if(!std::isfinite(volume))volume=1.;
        int hr=g_native_gallery.open(reinterpret_cast<intptr_t>(g_hwnd),path.data(),static_cast<uint32_t>(path.size()),r.left,r.top,r.right-r.left,r.bottom-r.top,d->GetBool("autoplay"),d->GetBool("muted"),static_cast<float>(std::clamp(volume,0.,1.)));
        if(hr!=0){Log("[Gallery Native] open failed HRESULT="+std::to_string(hr));return OscNativeGalleryReply(false,hr,nullptr,"native media open failed");}
        g_native_gallery_session=session;g_native_gallery_active.store(true,std::memory_order_release);OscNativeGalleryUpdateHoles(d,r);Log("[Gallery Native] direct media surface opened");return OscNativeGalleryReply(true);
    }
    if(session!=g_native_gallery_session||!g_native_gallery_active.load(std::memory_order_acquire))return OscNativeGalleryReply(false,0,nullptr,"no active media session");
    if(op=="close"){OscNativeGalleryCloseOnUi();return OscNativeGalleryReply(true);}
    if(op=="state"){OscNativeGalleryState s{};int hr=g_native_gallery.state(&s);return OscNativeGalleryReply(hr==0,hr,&s);}
    if(op=="rect"){RECT bounds{};bool visible=d->GetBool("visible")&&OscNativeGalleryBounds(d,bounds);int hr=g_native_gallery.rect(bounds.left,bounds.top,bounds.right-bounds.left,bounds.bottom-bounds.top,visible);if(hr==0&&visible)OscNativeGalleryUpdateHoles(d,bounds);return OscNativeGalleryReply(hr==0,hr);}
    if(op=="control"){int c=d->GetInt("action");double v=OscNativeGalleryNumber(d,"value");if(c<1||c>6||!std::isfinite(v))return OscNativeGalleryReply(false,0,nullptr,"invalid native control");int hr=g_native_gallery.control(static_cast<uint32_t>(c),v);return OscNativeGalleryReply(hr==0,hr);}
    return OscNativeGalleryReply(false,0,nullptr,"unsupported native Gallery operation");
}