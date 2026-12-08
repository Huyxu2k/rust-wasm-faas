use crate::wasi::http::types::{IncomingRequest, ResponseOutparam};

wit_bindgen::generate!({
    path: "../../wit",
    world: "faas",
    generate_all,
});

struct MyService;

impl Guest for MyService {
    #[doc = "/ Hàm dùng để khởi tạo dữ liệu cho Guest"]
    #[allow(async_fn_in_trait)]
    fn migrate() ->  Result<(), String> {
        // Call init sql
        todo!()
    }
}

impl exports::wasi::http::incoming_handler::Guest for MyService {
    fn handle(request: IncomingRequest, response_out: ResponseOutparam,) -> () {
        todo!()
    }
}