// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Input validation and feature macros.
//!
//! Each `check_*` macro returns early from the calling function with an
//! [`AllocationError`](crate::AllocationError) when its check fails.

/// Checks if the input slices have the same length.
///
/// This macro accepts multiple slices and verifies that all slices have the same length. If any
/// two slices have different lengths, it returns an `AllocationError::InputMismatch` error.
///
/// # Arguments
///
/// * `$input` - A variadic list of input slices to check for length equality.
///
/// # Example
///
/// ```
/// use nalufx_engine::check_input_lengths;
/// use nalufx_engine::AllocationError;
///
/// let daily_returns = vec![0.01, 0.02, -0.01];
/// let cash_flows = vec![1000.0, 1020.0, 1010.0];
/// check_input_lengths!(daily_returns, cash_flows)?;
/// # Ok::<(), AllocationError>(())
/// ```
#[macro_export]
macro_rules! check_input_lengths {
    ($($input:expr),+ $(,)?) => {{
        let lengths = vec![$($input.len()),+];
        if lengths.windows(2).any(|w| w[0] != w[1]) {
            return Err($crate::AllocationError::InputMismatch);
        }
        Ok::<(), $crate::AllocationError>(())
    }};
}

/// Checks if the input slices are empty.
///
/// This macro accepts multiple slices and verifies that none of the slices are empty. If any
/// slice is empty, it returns an `AllocationError::EmptyInput` error.
///
/// # Arguments
///
/// * `$input` - A variadic list of input slices to check for emptiness.
///
/// # Example
///
/// ```
/// use nalufx_engine::check_empty_inputs;
/// use nalufx_engine::AllocationError;
///
/// let daily_returns = vec![0.01, 0.02, -0.01];
/// let cash_flows = vec![1000.0, 1020.0, 1010.0];
/// check_empty_inputs!(daily_returns, cash_flows)?;
/// # Ok::<(), AllocationError>(())
/// ```
#[macro_export]
macro_rules! check_empty_inputs {
    ($($input:expr),+ $(,)?) => {{
        if $($input.is_empty())||+ {
            return Err($crate::AllocationError::EmptyInput);
        }
        Ok::<(), $crate::AllocationError>(())
    }};
}

/// Checks if the input slices contain invalid data (NaN or infinite values).
///
/// This macro accepts multiple slices and verifies that none of the slices contain NaN or
/// infinite values. If any slice contains invalid data, it returns an `AllocationError::InvalidData` error.
///
/// # Arguments
///
/// * `$input` - A variadic list of input slices to check for invalid data.
///
/// # Example
///
/// ```
/// use nalufx_engine::check_invalid_data;
/// use nalufx_engine::AllocationError;
///
/// let daily_returns: Vec<f64> = vec![0.01, 0.02, -0.01];
/// let cash_flows: Vec<f64> = vec![1000.0, 1020.0, 1010.0];
/// check_invalid_data!(daily_returns, cash_flows)?;
/// # Ok::<(), AllocationError>(())
/// ```
#[macro_export]
macro_rules! check_invalid_data {
    ($($input:expr),+ $(,)?) => {{
        if $($input.iter().any(|&x| x.is_nan() || x.is_infinite()))||+ {
            return Err($crate::AllocationError::InvalidData);
        }
        Ok::<(), $crate::AllocationError>(())
    }};
}

/// Checks if the input slices contain outlier values beyond the specified threshold.
///
/// This macro accepts multiple slices and a threshold value. It verifies that none of the slices
/// contain values beyond the specified threshold. If any slice contains outlier data, it returns
/// an `AllocationError::OutlierData` error.
///
/// # Arguments
///
/// * `$threshold` - The threshold value to check for outliers.
/// * `$input` - A variadic list of input slices to check for outlier data.
///
/// # Example
///
/// ```
/// use nalufx_engine::check_outliers;
/// use nalufx_engine::AllocationError;
///
/// let daily_returns: Vec<f64> = vec![0.01, 0.02, -0.01];
/// let cash_flows: Vec<f64> = vec![1000.0, 1020.0, 1010.0];
/// check_outliers!(1.0, daily_returns)?;
/// check_outliers!(1_000_000.0, cash_flows)?;
/// # Ok::<(), AllocationError>(())
/// ```
#[macro_export]
macro_rules! check_outliers {
    ($threshold:expr, $($input:expr),+ $(,)?) => {{
        if $($input.iter().any(|&x| x.abs() > $threshold))||+ {
            return Err($crate::AllocationError::OutlierData);
        }
        Ok::<(), $crate::AllocationError>(())
    }};
}

/// Handles the result of an operation and maps errors to a specified error type.
///
/// This macro accepts a result and an error type. If the result is an error, it maps the error
/// to the specified error type and returns it. If the result is Ok, it returns the value.
///
/// # Arguments
///
/// * `$result` - The result to handle.
/// * `$err_type` - The error type to map to in case of an error.
///
/// # Example
///
/// ```
/// use nalufx_engine::handle_result;
/// use nalufx_engine::AllocationError;
///
/// let parsed: Result<f64, std::num::ParseFloatError> = "0.25".parse();
/// let value = handle_result!(parsed, ForecastingError)?;
/// assert_eq!(value, 0.25);
///
/// let failed: Result<f64, std::num::ParseFloatError> = "x".parse();
/// assert!(matches!(handle_result!(failed, ForecastingError), Err(AllocationError::ForecastingError(_))));
/// # Ok::<(), AllocationError>(())
/// ```
#[macro_export]
macro_rules! handle_result {
    ($result:expr, $err_type:ident) => {
        match $result {
            Ok(val) => Ok(val),
            Err(err) => Err($crate::AllocationError::$err_type(err.to_string())),
        }
    };
}

/// Fills the feature matrix with values from the input slices.
///
/// This macro iterates over the input slices and fills the corresponding columns of the feature matrix.
///
/// # Arguments
///
/// * `$features` - The feature matrix to be filled.
/// * `$n` - The number of rows in the feature matrix.
/// * `$daily_returns` - A slice of daily returns.
/// * `$cash_flows` - A slice of cash flows.
/// * `$market_indices` - A slice of market indices.
/// * `$fund_characteristics` - A slice of fund characteristics.
///
/// # Example
///
/// ```
/// use nalufx_engine::fill_feature_matrix;
/// use nalufx_engine::AllocationError;
/// use ndarray::Array2;
///
/// let daily_returns: Vec<f64> = vec![0.01, 0.02, -0.01];
/// let cash_flows: Vec<f64> = vec![1000.0, 1020.0, 1010.0];
/// let market_indices: Vec<f64> = vec![1.0, 1.01, 1.02];
/// let fund_characteristics: Vec<f64> = vec![0.5, 0.6, 0.7];
/// let n = daily_returns.len();
/// let mut features = Array2::<f64>::zeros((n, 4));
/// fill_feature_matrix!(features, n, daily_returns, cash_flows, market_indices, fund_characteristics);
/// # Ok::<(), AllocationError>(())
/// ```
#[macro_export]
macro_rules! fill_feature_matrix {
    ($features:expr, $n:expr, $daily_returns:expr, $cash_flows:expr, $market_indices:expr, $fund_characteristics:expr) => {{
        for i in 0..$n {
            $features[[i, 0]] = $daily_returns[i];
            $features[[i, 1]] = $cash_flows[i];
            $features[[i, 2]] = $market_indices[i];
            $features[[i, 3]] = $fund_characteristics[i];
        }
    }};
}

/// Normalizes the features by subtracting the mean and dividing by the standard deviation.
///
/// This macro calculates the mean and standard deviation of the features along the specified axis,
/// then normalizes the feature matrix.
///
/// # Arguments
///
/// * `$features` - The feature matrix to be normalized.
///
/// # Example
///
/// ```
/// use nalufx_engine::normalize_features;
/// use nalufx_engine::fill_feature_matrix;
/// use nalufx_engine::AllocationError;
/// use ndarray::Array2;
/// use ndarray::Axis;
///
/// let daily_returns: Vec<f64> = vec![0.01, 0.02, -0.01];
/// let cash_flows: Vec<f64> = vec![1000.0, 1020.0, 1010.0];
/// let market_indices: Vec<f64> = vec![1.0, 1.01, 1.02];
/// let fund_characteristics: Vec<f64> = vec![0.5, 0.6, 0.7];
/// let n = daily_returns.len();
/// let mut features = Array2::<f64>::zeros((n, 4));
/// fill_feature_matrix!(features, n, daily_returns, cash_flows, market_indices, fund_characteristics);
/// normalize_features!(features);
/// assert!(features.iter().all(|x| x.is_finite()));
///
/// // A constant column is centred, not divided into NaN.
/// let mut constant = Array2::<f64>::ones((3, 1));
/// normalize_features!(constant);
/// assert!(constant.iter().all(|&x| x == 0.0));
///
/// // An empty matrix is left as it is rather than panicking.
/// let mut empty = Array2::<f64>::zeros((0, 4));
/// normalize_features!(empty);
/// # Ok::<(), AllocationError>(())
/// ```
#[macro_export]
macro_rules! normalize_features {
    ($features:expr) => {{
        use ndarray::Axis;
        // An empty matrix has no mean and nothing to normalise.
        if let Some(mean) = $features.mean_axis(Axis(0)) {
            // A constant column has a standard deviation of 0; it is only
            // centred (to all zeros) rather than divided into NaN.
            let std_dev = $features.std_axis(Axis(0), 0.0).mapv(|s| if s > 0.0 { s } else { 1.0 });
            $features -= &mean;
            $features /= &std_dev;
        }
    }};
}

/// Extracts and normalizes features from the input data.
///
/// This macro takes in the daily returns, cash flows, market indices, and fund characteristics,
/// and extracts them into a feature matrix. The feature matrix is then normalized by subtracting
/// the mean and dividing by the standard deviation along each column.
///
/// # Arguments
///
/// * `$features` - The mutable feature matrix to be filled and normalized.
/// * `$daily_returns` - A slice of daily returns.
/// * `$cash_flows` - A slice of cash flows.
/// * `$market_indices` - A slice of market indices.
/// * `$fund_characteristics` - A slice of fund characteristics.
///
/// # Returns
///
/// The normalized feature matrix.
///
/// # Example
///
/// ```
/// use nalufx_engine::extract_features;
/// use nalufx_engine::normalize_features;
/// use nalufx_engine::fill_feature_matrix;
/// use nalufx_engine::AllocationError;
/// use ndarray::Array2;
///
/// let daily_returns: Vec<f64> = vec![0.01, 0.02, -0.01];
/// let cash_flows: Vec<f64> = vec![1000.0, 1020.0, 1010.0];
/// let market_indices: Vec<f64> = vec![1.0, 1.01, 1.02];
/// let fund_characteristics: Vec<f64> = vec![0.5, 0.6, 0.7];
/// let mut features = Array2::<f64>::zeros((daily_returns.len(), 4));
/// let normalized_features = extract_features!(daily_returns, cash_flows, market_indices, fund_characteristics)?;
/// # Ok::<(), AllocationError>(())
/// ```
#[macro_export]
macro_rules! extract_features {
    ($daily_returns:expr, $cash_flows:expr, $market_indices:expr, $fund_characteristics:expr) => {{
        let n = $daily_returns.len();
        let mut features = ndarray::Array2::<f64>::zeros((n, 4));
        $crate::fill_feature_matrix!(
            features,
            n,
            $daily_returns,
            $cash_flows,
            $market_indices,
            $fund_characteristics
        );
        $crate::normalize_features!(features);
        Ok::<_, $crate::AllocationError>(features)
    }};
}
