# Breusch-Godfrey LM(1) by lmtest::bgtest on the inputs sealed in serial.v1.json (#36).
# Run from the repository root:  Rscript test/reference/derive-bgtest.R
# It writes test/reference/serial-lmtest.v1.json; derive-oracle.py then refuses any
# disagreement beyond 1e-7 with the statsmodels values it seals in serial.v1.json.
library(jsonlite)
library(lmtest)
stopifnot(as.character(packageVersion("lmtest")) == "0.9.40")
oracle <- fromJSON("test/reference/serial.v1.json", simplifyVector = FALSE)
cases <- list()
for (name in setdiff(names(oracle), c("provenance", "protocol"))) {
  input <- oracle[[name]]$input
  ids <- names(input$positions)
  ids <- ids[order(unlist(input$positions[ids]))]
  frame <- do.call(rbind, lapply(ids, function(id) as.data.frame(input$values[[id]])))
  regressors <- setdiff(names(frame), "y")
  model <- reformulate(regressors, response = "y")
  test <- bgtest(model, order = 1, type = "Chisq", fill = 0, data = frame)
  cases[[name]] <- list(statistic = unname(test$statistic), p_value = unname(test$p.value))
}
out <- list(
  provenance = sprintf("R %s, lmtest %s: bgtest(order = 1, type = \"Chisq\", fill = 0) in declared serial order.",
                       getRversion(), packageVersion("lmtest")),
  cases = cases
)
writeLines(toJSON(out, auto_unbox = TRUE, digits = NA, pretty = TRUE), "test/reference/serial-lmtest.v1.json", useBytes = TRUE)
